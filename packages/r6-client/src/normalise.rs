use std::collections::BTreeMap;

use crate::lenient::{Loose, Record};
use crate::ranks::round_js;
use crate::types::{
    CurrentRanks, LegendsInfo, OperatorStats, QueueRank, QueueRecords, RankedStats,
    SeasonLegendsRecord, SeasonModeRecord, SeasonRankRecord,
};
use crate::wire::{
    ConfigWire, LegendsRecordWire, ModeRecordWire, ModeRecordsWire, OperatorWire, ProfileWire,
    RankRecordWire, RankRecordsWire,
};
use crate::{
    Platform, PlayerProfile, ProfileResponse, Queue, R6Error, RankInfo, slug_to_rank_info,
};

const DEFAULT_RANKED_SOLO_BOMB_MODE: &str = "ranked-solo-bomb";
const MAX_LEADERBOARD_POSITION: f64 = 10_000.0;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfigResponse {
    pub current_season: String,
    pub ranked_bomb_mode: String,
    pub ranked_solo_bomb_mode: String,
}

impl ConfigResponse {
    #[must_use]
    pub fn mode(&self, queue: Queue) -> &str {
        match queue {
            Queue::Flex => &self.ranked_bomb_mode,
            Queue::Solo => &self.ranked_solo_bomb_mode,
        }
    }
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
    let ranked_solo_bomb_mode = slugs
        .ranked_solo_bomb_mode
        .value()
        .filter(|slug| non_blank(slug))
        .unwrap_or_else(|| DEFAULT_RANKED_SOLO_BOMB_MODE.into());
    Ok(ConfigResponse {
        current_season: current_season.ok_or_else(missing_slugs)?,
        ranked_bomb_mode: ranked_bomb_mode.ok_or_else(missing_slugs)?,
        ranked_solo_bomb_mode,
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

fn parse_queue_records(
    seasons: RankRecordsWire,
    max_rank_season: Loose<String>,
    leaderboard_position: Loose<f64>,
) -> QueueRecords {
    QueueRecords {
        leaderboard_position: positive_integer(leaderboard_position.value()),
        max_rank_season: max_rank_season.value().filter(|season| non_blank(season)),
        seasons: seasons
            .into_iter()
            .filter_map(|(season, record)| Some((season, parse_rank_record(record.value()?)?)))
            .collect(),
    }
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
        flex: parse_queue_records(
            profile.ranked_season_records,
            profile.max_rank_season,
            profile.leaderboard_position,
        ),
        solo: parse_queue_records(
            profile
                .ranked_solo_season_records
                .value()
                .unwrap_or_default(),
            profile.ranked_solo_max_rank_season,
            profile.ranked_solo_leaderboard_position,
        ),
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

struct QueueSummary {
    current: QueueRank,
    season_peak: RankInfo,
    all_time_peak: RankInfo,
    stats: RankedStats,
}

fn ranked_stats(record: Option<&SeasonModeRecord>) -> RankedStats {
    let record = record.cloned().unwrap_or_default();
    let games = record.wins + record.losses;
    RankedStats {
        kd: round_js(record.kills / record.deaths.max(1.0) * 100.0) / 100.0,
        win_rate: if games > 0.0 {
            round_js(record.wins / games * 100.0)
        } else {
            0.0
        },
        kills: record.kills,
        deaths: record.deaths,
        wins: record.wins,
        losses: record.losses,
    }
}

fn higher_stats(left: &RankedStats, right: &RankedStats) -> RankedStats {
    RankedStats {
        kd: left.kd.max(right.kd),
        win_rate: left.win_rate.max(right.win_rate),
        kills: left.kills.max(right.kills),
        deaths: left.deaths.max(right.deaths),
        wins: left.wins.max(right.wins),
        losses: left.losses.max(right.losses),
    }
}

fn higher_rank<'a>(left: &'a RankInfo, right: &'a RankInfo) -> &'a RankInfo {
    let right_is_higher = right
        .tier
        .total_cmp(&left.tier)
        .then(right.rp.total_cmp(&left.rp))
        .is_gt();
    if right_is_higher { right } else { left }
}

fn summarise_queue(
    queue: Queue,
    records: &QueueRecords,
    modes: Option<&BTreeMap<String, SeasonModeRecord>>,
    config: &ConfigResponse,
) -> Result<QueueSummary, R6Error> {
    let current_record = records.seasons.get(&config.current_season);
    let season_peak = rank(current_record, true)?;
    let all_time_peak = match records
        .max_rank_season
        .as_ref()
        .and_then(|season| records.seasons.get(season))
    {
        Some(record) => rank(Some(record), true)?,
        None => season_peak.clone(),
    };
    Ok(QueueSummary {
        current: QueueRank {
            queue,
            rank: rank(current_record, false)?,
            leaderboard_position: records
                .leaderboard_position
                .filter(|position| *position <= MAX_LEADERBOARD_POSITION),
        },
        season_peak,
        all_time_peak,
        stats: ranked_stats(modes.and_then(|modes| modes.get(config.mode(queue)))),
    })
}

pub fn normalise_profile(
    platform: Platform,
    response: &ProfileResponse,
    config: &ConfigResponse,
    queue: Option<Queue>,
) -> Result<PlayerProfile, R6Error> {
    let modes = response.season_mode_records.get(&config.current_season);
    let flex = summarise_queue(Queue::Flex, &response.flex, modes, config)?;
    let solo = summarise_queue(Queue::Solo, &response.solo, modes, config)?;
    let peak_rank_all_time = higher_rank(&flex.all_time_peak, &solo.all_time_peak).clone();
    let (current_ranks, peak_rank_season, stats) = match queue {
        Some(Queue::Flex) => (
            CurrentRanks::Single(flex.current),
            flex.season_peak,
            flex.stats,
        ),
        Some(Queue::Solo) => (
            CurrentRanks::Single(solo.current),
            solo.season_peak,
            solo.stats,
        ),
        None => (
            CurrentRanks::Both {
                flex: flex.current,
                solo: solo.current,
            },
            higher_rank(&flex.season_peak, &solo.season_peak).clone(),
            higher_stats(&flex.stats, &solo.stats),
        ),
    };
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
        current_ranks,
        peak_rank_season,
        peak_rank_all_time,
        current_legends: response
            .legend_season_records
            .get(&config.current_season)
            .and_then(|record| record.current.clone()),
        peak_legends: response
            .legend_season_records
            .values()
            .filter_map(|record| record.peak.as_ref())
            .max_by(|left, right| left.mmr.total_cmp(&right.mmr))
            .cloned(),
        stats,
        headshot_percent: response.hs,
        top_operator,
    })
}
