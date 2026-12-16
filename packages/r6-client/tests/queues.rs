use r6_client::{
    ConfigResponse, CurrentRanks, Platform, PlayerProfile, Queue, normalise_profile,
    parse_profile_response,
};
use serde_json::{Value, json};

fn mode(wins: u32, losses: u32, kills: u32, deaths: u32) -> Value {
    json!({"season": "now", "mode": "bomb", "wins": wins, "losses": losses, "kills": kills, "deaths": deaths})
}

fn rank(rank: &str, max_rank: &str, points: u32) -> Value {
    json!({"season": "now", "rank": rank, "max_rank": max_rank, "rank_points": points, "max_rank_points": points})
}

fn profile() -> Value {
    json!({
        "id": "id", "user_id": "user", "username": "Player", "platform": "pc", "level": 10,
        "leaderboard_position": 7224, "ranked_solo_leaderboard_position": 151,
        "max_rank_season": "old", "ranked_solo_max_rank_season": "now",
        "ranked_season_records": {
            "now": rank("v7-diamond-v", "v7-diamond-v", 4000),
            "old": rank("v7-emerald-i", "v7-emerald-i", 3950)
        },
        "ranked_solo_season_records": {"now": rank("v7-champion-iv", "v7-champion-iv", 4618)},
        "season_mode_records": {"now": {
            "ranked-bomb": mode(16, 8, 119, 101),
            "ranked-solo-bomb": mode(38, 14, 359, 189)
        }}
    })
}

fn normalise(value: &Value, queue: Option<Queue>) -> PlayerProfile {
    let config = ConfigResponse {
        current_season: "now".into(),
        ranked_bomb_mode: "ranked-bomb".into(),
        ranked_solo_bomb_mode: "ranked-solo-bomb".into(),
    };
    let response = parse_profile_response(value.to_string().as_bytes()).unwrap();
    normalise_profile(Platform::Pc, &response, &config, queue).unwrap()
}

fn names(ranks: &CurrentRanks) -> Vec<(Queue, String, Option<f64>)> {
    ranks
        .queues()
        .into_iter()
        .map(|entry| {
            (
                entry.queue,
                entry.rank.name.clone(),
                entry.leaderboard_position,
            )
        })
        .collect()
}

#[test]
fn duo_is_an_alias_for_solo() {
    assert_eq!(Queue::parse("duo"), Some(Queue::Solo));
}

#[test]
fn combined_view_shows_flex_then_solo_with_their_own_positions() {
    assert_eq!(
        names(&normalise(&profile(), None).current_ranks),
        vec![
            (Queue::Flex, "Diamond V".into(), Some(7224.0)),
            (Queue::Solo, "Champion IV".into(), Some(151.0)),
        ]
    );
}

#[test]
fn combined_view_uses_flex_for_the_emblem() {
    assert_eq!(
        normalise(&profile(), None).current_ranks.emblem().name,
        "Diamond V"
    );
}

#[test]
fn combined_stats_take_the_higher_value_of_each_stat() {
    let stats = normalise(&profile(), None).stats;
    assert_eq!(
        (stats.kd, stats.win_rate, stats.kills, stats.losses),
        (1.9, 73.0, 359.0, 14.0)
    );
}

#[test]
fn queue_view_shows_only_that_queue() {
    let profile = normalise(&profile(), Some(Queue::Flex));
    assert_eq!(
        (
            names(&profile.current_ranks),
            profile.stats.kd,
            profile.peak_rank_season.name
        ),
        (
            vec![(Queue::Flex, "Diamond V".into(), Some(7224.0))],
            1.18,
            "Diamond V".into()
        )
    );
}

#[test]
fn all_time_peak_considers_both_queues_in_every_view() {
    for queue in [None, Some(Queue::Flex), Some(Queue::Solo)] {
        assert_eq!(
            normalise(&profile(), queue).peak_rank_all_time.name,
            "Champion IV"
        );
    }
}

#[test]
fn missing_solo_history_shows_unranked_solo() {
    let mut value = profile();
    let record = value.as_object_mut().unwrap();
    for key in [
        "ranked_solo_season_records",
        "ranked_solo_max_rank_season",
        "ranked_solo_leaderboard_position",
    ] {
        record.remove(key);
    }
    assert_eq!(
        normalise(&value, Some(Queue::Solo))
            .current_ranks
            .emblem()
            .name,
        "Unranked"
    );
}
