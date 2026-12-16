mod lenient;
mod normalise;
mod ranks;
mod types;
mod wire;

pub use normalise::{
    ConfigResponse, normalise_profile, parse_config_response, parse_profile_response,
};
pub use ranks::{RANK_NAMES, rank_name_to_tier, round_js, slug_to_rank_info, tier_to_rank_info};
pub use types::{
    CurrentRanks, LegendsInfo, Platform, PlayerProfile, ProfileResponse, Queue, QueueRank, R6Error,
    RankInfo, RankedStats,
};

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn bytes(value: &Value) -> Vec<u8> {
        value.to_string().into_bytes()
    }

    mod tier_to_rank_info {
        use super::*;

        #[test]
        fn rounds_half_tier_up_to_named_rank() {
            assert_eq!(tier_to_rank_info(0.5, 100.0).name, "Copper V");
        }

        #[test]
        fn clamps_negative_tier_to_zero() {
            assert_eq!(tier_to_rank_info(-0.5, 100.0).tier, 0.0);
        }

        #[test]
        fn clamps_out_of_range_tier_to_champion() {
            assert_eq!(tier_to_rank_info(99.0, 100.0).tier, 40.0);
        }
    }

    mod slug_to_rank_info {
        use super::*;

        #[test]
        fn resolves_legacy_champion_name() {
            let champion = slug_to_rank_info(Some("v7-champion"), 5000.0, Some(12.0)).unwrap();
            assert_eq!(champion.name, "Champion");
        }

        #[test]
        fn preserves_champion_number() {
            let champion = slug_to_rank_info(Some("v7-champion"), 5000.0, Some(12.0)).unwrap();
            assert_eq!(champion.champ_number, Some(12.0));
        }

        #[test]
        fn rejects_unknown_slug() {
            assert!(slug_to_rank_info(Some("future-rank"), 0.0, None).is_err());
        }
    }

    mod parse_profile_response {
        use super::*;

        fn minimal_profile() -> serde_json::Value {
            json!({
                "id": "id", "user_id": "user", "username": "Player", "platform": "pc",
                "level": 10, "max_rank_season": "Y10S2",
                "ranked_season_records": {}, "season_mode_records": {},
                "hs": 101, "leaderboard_position": 0,
                "top_operators": { "attacker": [{"operator": "sledge", "rounds_played": 5}] }
            })
        }

        #[test]
        fn drops_out_of_range_headshot_percent() {
            let parsed = parse_profile_response(&bytes(&minimal_profile())).unwrap();
            assert_eq!(parsed.hs, None);
        }

        #[test]
        fn drops_non_positive_leaderboard_position() {
            let parsed = parse_profile_response(&bytes(&minimal_profile())).unwrap();
            assert_eq!(parsed.flex.leaderboard_position, None);
        }

        #[test]
        fn keeps_valid_attacker_operators() {
            let parsed = parse_profile_response(&bytes(&minimal_profile())).unwrap();
            assert_eq!(parsed.attackers.len(), 1);
        }

        #[test]
        fn rejects_empty_object() {
            assert!(parse_profile_response(&bytes(&json!({}))).is_err());
        }

        #[test]
        fn accepts_profile_without_ranked_history() {
            let mut value = minimal_profile();
            value["max_rank_season"] = Value::Null;
            let parsed = parse_profile_response(&bytes(&value)).unwrap();
            assert_eq!(parsed.flex.max_rank_season, None);
        }

        #[test]
        fn skips_malformed_mode_records_without_failing() {
            let mut value = minimal_profile();
            value["season_mode_records"] = json!({"Y10S1": [], "Y10S2": {"ranked": 7}});
            let parsed = parse_profile_response(&bytes(&value)).unwrap();
            assert_eq!(
                parsed.season_mode_records.keys().collect::<Vec<_>>(),
                ["Y10S2"]
            );
        }
    }

    mod parse_config_response {
        use super::*;

        fn config(slugs: Value) -> Value {
            json!({"constants": {"slugs": slugs}, "maps": {}})
        }

        #[test]
        fn reads_current_season_and_ranked_modes_with_solo_fallback() {
            let value = config(json!({"current_season": "Y10S2", "ranked_bomb_mode": "ranked"}));
            assert_eq!(
                parse_config_response(&bytes(&value)),
                Ok(ConfigResponse {
                    current_season: "Y10S2".into(),
                    ranked_bomb_mode: "ranked".into(),
                    ranked_solo_bomb_mode: "ranked-solo-bomb".into(),
                })
            );
        }

        #[test]
        fn rejects_blank_or_mistyped_slugs() {
            let value = config(json!({"current_season": " ", "ranked_bomb_mode": 1}));
            assert!(parse_config_response(&bytes(&value)).is_err());
        }
    }

    mod normalise_profile {
        use super::*;

        fn profile_with_zero_deaths() -> PlayerProfile {
            let value = json!({
                "id": "id", "user_id": "user", "username": "Player", "platform": "pc",
                "level": 10, "max_rank_season": "Y10S2",
                "ranked_season_records": {"Y10S2": {
                    "season": "Y10S2", "rank": "gold-i", "max_rank": "platinum-v",
                    "rank_points": 3000, "max_rank_points": 3200
                }},
                "season_mode_records": {"Y10S2": {"ranked": {
                    "season": "Y10S2", "mode": "ranked", "kills": 5, "deaths": 0,
                    "wins": 1, "losses": 1
                }}},
                "top_operators": {
                    "attacker": [{"operator": "sledge", "rounds_played": 4}],
                    "defender": [{"operator": "smoke", "rounds_played": 4}]
                }
            });
            let parsed = parse_profile_response(&bytes(&value)).unwrap();
            let config = ConfigResponse {
                current_season: "Y10S2".into(),
                ranked_bomb_mode: "ranked".into(),
                ranked_solo_bomb_mode: "ranked-solo".into(),
            };
            normalise_profile(Platform::Pc, &parsed, &config, Some(Queue::Flex)).unwrap()
        }

        #[test]
        fn treats_zero_deaths_as_one_for_kd() {
            assert_eq!(profile_with_zero_deaths().stats.kd, 5.0);
        }

        #[test]
        fn preserves_zero_deaths_in_output() {
            assert_eq!(profile_with_zero_deaths().stats.deaths, 0.0);
        }

        #[test]
        fn computes_win_rate_from_wins_and_losses() {
            assert_eq!(profile_with_zero_deaths().stats.win_rate, 50.0);
        }

        #[test]
        fn picks_most_played_operator_on_tie_by_order() {
            assert_eq!(
                profile_with_zero_deaths().top_operator.as_deref(),
                Some("Sledge")
            );
        }
    }
}
