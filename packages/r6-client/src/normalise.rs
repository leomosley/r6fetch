use std::collections::BTreeMap;

use crate::lenient::{Loose, Record};
use crate::ranks::round_js;
use crate::types::{
    LegendsInfo, OperatorStats, SeasonLegendsRecord, SeasonModeRecord, SeasonRankRecord,
};
use crate::wire::{
    ConfigWire, LegendsRecordWire, ModeRecordWire, ModeRecordsWire, OperatorWire, ProfileWire,
    RankRecordWire,
};
use crate::{Platform, PlayerProfile, ProfileResponse, R6Error, RankInfo, slug_to_rank_info};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfigResponse {
    pub current_season: String,
    pub ranked_bomb_mode: String,
}

fn non_negative_number(value: Option<f64>) -> Option<f64> {
    value.filter(|number| number.is_finite() && *number >= 0.0)
}

fn non_negative_integer(value: Option<f64>) -> Option<f64> {
    non_negative_number(value).filter(|number| number.fract() == 0.0)
}

fn positive_integer(value: Option<f64>) -> Option<f64> {
    non_negative_integer(value).filter(|number| *number > 0.0)
}

fn non_empty(value: Loose<String>) -> Option<String> {
    value.value().filter(|text| !text.is_empty())
}

fn non_blank(value: &str) -> bool {
    !value.trim().is_empty()
}

pub fn parse_config_response(body: &[u8]) -> Result<ConfigResponse, R6Error> {
    let missing_slugs = || R6Error::Decode("Config response is missing required slugs".into());
    let config: ConfigWire = serde_json::from_slice(body)
        .map_err(|error| R6Error::Decode(format!("Failed to decode config response: {error}")))?;
    let slugs = config.constants.slugs;
    let current_season = slugs.current_season.value().filter(|slug| non_blank(slug));
    let ranked_bomb_mode = slugs
        .ranked_bomb_mode
        .value()
        .filter(|slug| non_blank(slug));
    Ok(ConfigResponse {
        current_season: current_season.ok_or_else(missing_slugs)?,
        ranked_bomb_mode: ranked_bomb_mode.ok_or_else(missing_slugs)?,
    })
}

fn parse_rank_record(record: RankRecordWire) -> Option<SeasonRankRecord> {
    non_empty(record.season)?;
    Some(SeasonRankRecord {
        rank: non_empty(record.rank)?,
        max_rank: non_empty(record.max_rank)?,
        rank_points: non_negative_number(record.rank_points.value())?,
        max_rank_points: non_negative_number(record.max_rank_points.value())?,
        rank_position: positive_integer(record.rank_position.value()),
        max_rank_position: positive_integer(record.max_rank_position.value()),
    })
}

fn parse_legends_info(
    rank: Option<&str>,
    points: Loose<f64>,
    position: Loose<f64>,
) -> Option<LegendsInfo> {
    if rank? != "legend-division" {
        return None;
    }
    Some(LegendsInfo {
        mmr: non_negative_number(points.value())?,
        position: positive_integer(position.value()),
    })
}

fn parse_legends_record(record: LegendsRecordWire) -> Option<SeasonLegendsRecord> {
    record.season.value().filter(|season| non_blank(season))?;
    let rank = record.rank.value();
    let max_rank = record.max_rank.value();
    Some(SeasonLegendsRecord {
        current: parse_legends_info(rank.as_deref(), record.rank_points, record.position),
        peak: parse_legends_info(
            max_rank.as_deref(),
            record.max_rank_points,
            record.max_position,
        ),
    })
}

fn parse_mode_record(record: ModeRecordWire) -> Option<SeasonModeRecord> {
    record.season.value()?;
    record.mode.value()?;
    let count = |value: Loose<f64>| non_negative_integer(value.value()).unwrap_or(0.0);
    Some(SeasonModeRecord {
        wins: count(record.wins),
        losses: count(record.losses),
        kills: count(record.kills),
        deaths: count(record.deaths),
    })
}

fn parse_mode_records(modes: ModeRecordsWire) -> BTreeMap<String, SeasonModeRecord> {
    modes
        .into_iter()
        .filter_map(|(mode, record)| Some((mode, parse_mode_record(record.value()?)?)))
        .collect()
}

fn parse_operators(operators: Loose<Vec<Record<OperatorWire>>>) -> Vec<OperatorStats> {
    operators
        .value()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let record = entry.value()?;
            Some(OperatorStats {
                operator: record.operator.value()?,
                rounds_played: non_negative_integer(record.rounds_played.value()).unwrap_or(0.0),
            })
        })
        .collect()
}

pub fn parse_profile_response(body: &[u8]) -> Result<ProfileResponse, R6Error> {
    let missing_fields = || R6Error::Decode("Profile response is missing required fields".into());
    let profile: ProfileWire = serde_json::from_slice(body)
        .map_err(|error| R6Error::Decode(format!("Failed to decode profile response: {error}")))?;
    let required = [
        &profile.id,
        &profile.user_id,
        &profile.username,
        &profile.platform,
    ];
    if !required.iter().all(|value| non_blank(value)) {
        return Err(missing_fields());
    }
    let level = non_negative_integer(Some(profile.level)).ok_or_else(missing_fields)?;
    let ranked_season_records = profile
        .ranked_season_records
        .into_iter()
        .filter_map(|(season, record)| Some((season, parse_rank_record(record.value()?)?)))
        .collect();
    let season_mode_records = profile
        .season_mode_records
        .into_iter()
        .filter_map(|(season, modes)| Some((season, parse_mode_records(modes.value()?))))
        .collect();
    let legend_season_records = profile
        .legend_season_records
        .value()
        .into_iter()
        .flatten()
        .filter_map(|(season, record)| Some((season, parse_legends_record(record.value()?)?)))
        .collect();
    let top_operators = profile.top_operators.value().unwrap_or_default();
    Ok(ProfileResponse {
        username: profile.username,
        level,
        hs: non_negative_number(profile.hs.value()).filter(|number| *number <= 100.0),
        leaderboard_position: positive_integer(profile.leaderboard_position.value()),
        max_rank_season: profile
            .max_rank_season
            .value()
            .filter(|season| non_blank(season)),
        ranked_season_records,
        legend_season_records,
        season_mode_records,
        attackers: parse_operators(top_operators.attacker),
        defenders: parse_operators(top_operators.defender),
    })
}

fn is_champion(slug: &str) -> bool {
    let lower = slug.to_lowercase();
    lower == "champion" || lower.contains("champion-")
}

fn rank(record: Option<&SeasonRankRecord>, peak: bool) -> Result<RankInfo, R6Error> {
    let Some(record) = record else {
        return slug_to_rank_info(None, 0.0, None);
    };
    let (slug, rp, position) = if peak {
        (
            &record.max_rank,
            record.max_rank_points,
            record.max_rank_position,
        )
    } else {
        (&record.rank, record.rank_points, record.rank_position)
    };
    slug_to_rank_info(
        Some(slug),
        rp,
        is_champion(slug).then_some(position).flatten(),
    )
}

fn capitalize_first_utf16(value: &str) -> String {
    let mut characters = value.chars();
    let Some(first) = characters.next() else {
        return String::new();
    };
    first.to_uppercase().collect::<String>() + characters.as_str()
}

pub fn normalise_profile(
    platform: Platform,
    response: &ProfileResponse,
    current_season: &str,
    ranked_bomb_mode: &str,
) -> Result<PlayerProfile, R6Error> {
    let current_record = response.ranked_season_records.get(current_season);
    let current_rank = rank(current_record, false)?;
    let peak_rank_season = rank(current_record, true)?;
    let peak_rank_all_time = match response
        .max_rank_season
        .as_ref()
        .and_then(|season| response.ranked_season_records.get(season))
    {
        Some(record) => rank(Some(record), true)?,
        None => peak_rank_season.clone(),
    };
    let stats = response
        .season_mode_records
        .get(current_season)
        .and_then(|modes| modes.get(ranked_bomb_mode));
    let kills = stats.map_or(0.0, |value| value.kills);
    let deaths = stats.map_or(0.0, |value| value.deaths);
    let wins = stats.map_or(0.0, |value| value.wins);
    let losses = stats.map_or(0.0, |value| value.losses);
    let mut operators: Vec<&OperatorStats> = response
        .attackers
        .iter()
        .chain(&response.defenders)
        .collect();
    operators.sort_by(|left, right| right.rounds_played.total_cmp(&left.rounds_played));
    let top_operator = operators
        .first()
        .filter(|operator| !operator.operator.is_empty())
        .map(|operator| capitalize_first_utf16(&operator.operator));
    Ok(PlayerProfile {
        username: response.username.clone(),
        platform,
        level: response.level,
        current_rank,
        peak_rank_season,
        peak_rank_all_time,
        current_legends: response
            .legend_season_records
            .get(current_season)
            .and_then(|record| record.current.clone()),
        peak_legends: response
            .legend_season_records
            .values()
            .filter_map(|record| record.peak.as_ref())
            .max_by(|left, right| left.mmr.total_cmp(&right.mmr))
            .cloned(),
        leaderboard_position: response
            .leaderboard_position
            .filter(|position| *position <= 10_000.0),
        kd: round_js(kills / deaths.max(1.0) * 100.0) / 100.0,
        win_rate: if wins + losses > 0.0 {
            round_js(wins / (wins + losses) * 100.0)
        } else {
            0.0
        },
        kills,
        deaths,
        wins,
        losses,
        headshot_percent: response.hs,
        top_operator,
    })
}
