use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::ranks::round_js;
use crate::types::{
    CurrentRanks, LegendsInfo, OperatorStats, QueueRank, QueueRecords, RankedStats,
    SeasonLegendsRecord, SeasonModeRecord, SeasonRankRecord,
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

struct QueueFields {
    seasons: &'static str,
    max_rank_season: &'static str,
    leaderboard_position: &'static str,
}

const fn queue_fields(queue: Queue) -> QueueFields {
    match queue {
        Queue::Flex => QueueFields {
            seasons: "ranked_season_records",
            max_rank_season: "max_rank_season",
            leaderboard_position: "leaderboard_position",
        },
        Queue::Solo => QueueFields {
            seasons: "ranked_solo_season_records",
            max_rank_season: "ranked_solo_max_rank_season",
            leaderboard_position: "ranked_solo_leaderboard_position",
        },
    }
}

fn object(value: &Value) -> Option<&Map<String, Value>> {
    value.as_object()
}

fn finite_number(value: Option<&Value>) -> Option<f64> {
    value?.as_f64().filter(|number| number.is_finite())
}

fn non_negative_number(value: Option<&Value>) -> Option<f64> {
    finite_number(value).filter(|number| *number >= 0.0)
}

fn non_negative_integer(value: Option<&Value>) -> Option<f64> {
    non_negative_number(value).filter(|number| number.fract() == 0.0)
}

fn positive_integer(value: Option<&Value>) -> Option<f64> {
    non_negative_integer(value).filter(|number| *number > 0.0)
}

fn required_nonblank<'a>(record: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    record
        .get(key)?
        .as_str()
        .filter(|value| !value.trim().is_empty())
}

pub fn parse_config_response(value: &Value) -> Result<ConfigResponse, R6Error> {
    let slugs = object(value)
        .and_then(|root| root.get("constants"))
        .and_then(object)
        .and_then(|constants| constants.get("slugs"))
        .and_then(object)
        .ok_or_else(|| R6Error::Decode("Config response is missing required slugs".into()))?;
    let current_season = required_nonblank(slugs, "current_season")
        .ok_or_else(|| R6Error::Decode("Config response is missing required slugs".into()))?;
    let ranked_bomb_mode = required_nonblank(slugs, "ranked_bomb_mode")
        .ok_or_else(|| R6Error::Decode("Config response is missing required slugs".into()))?;
    let ranked_solo_bomb_mode =
        required_nonblank(slugs, "ranked_solo_bomb_mode").unwrap_or(DEFAULT_RANKED_SOLO_BOMB_MODE);
    Ok(ConfigResponse {
        current_season: current_season.into(),
        ranked_bomb_mode: ranked_bomb_mode.into(),
        ranked_solo_bomb_mode: ranked_solo_bomb_mode.into(),
    })
}

fn parse_rank_record(value: &Value) -> Option<SeasonRankRecord> {
    let record = object(value)?;
    let _season = record
        .get("season")?
        .as_str()
        .filter(|value| !value.is_empty())?;
    let rank = record
        .get("rank")?
        .as_str()
        .filter(|value| !value.is_empty())?;
    let max_rank = record
        .get("max_rank")?
        .as_str()
        .filter(|value| !value.is_empty())?;
    Some(SeasonRankRecord {
        rank: rank.into(),
        max_rank: max_rank.into(),
        rank_points: non_negative_number(record.get("rank_points"))?,
        max_rank_points: non_negative_number(record.get("max_rank_points"))?,
        rank_position: positive_integer(record.get("rank_position")),
        max_rank_position: positive_integer(record.get("max_rank_position")),
    })
}

fn parse_legends_info(record: &Map<String, Value>, peak: bool) -> Option<LegendsInfo> {
    let (rank, points, position) = if peak {
        ("max_rank", "max_rank_points", "max_position")
    } else {
        ("rank", "rank_points", "position")
    };
    if record.get(rank)?.as_str()? != "legend-division" {
        return None;
    }
    Some(LegendsInfo {
        mmr: non_negative_number(record.get(points))?,
        position: positive_integer(record.get(position)),
    })
}

fn parse_legends_record(value: &Value) -> Option<SeasonLegendsRecord> {
    let record = object(value)?;
    required_nonblank(record, "season")?;
    Some(SeasonLegendsRecord {
        current: parse_legends_info(record, false),
        peak: parse_legends_info(record, true),
    })
}

fn parse_mode_record(value: &Value) -> Option<SeasonModeRecord> {
    let record = object(value)?;
    record.get("season")?.as_str()?;
    record.get("mode")?.as_str()?;
    Some(SeasonModeRecord {
        wins: non_negative_integer(record.get("wins")).unwrap_or(0.0),
        losses: non_negative_integer(record.get("losses")).unwrap_or(0.0),
        kills: non_negative_integer(record.get("kills")).unwrap_or(0.0),
        deaths: non_negative_integer(record.get("deaths")).unwrap_or(0.0),
    })
}

fn parse_operators(value: Option<&Value>) -> Vec<OperatorStats> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let record = object(entry)?;
            Some(OperatorStats {
                operator: record.get("operator")?.as_str()?.into(),
                rounds_played: non_negative_integer(record.get("rounds_played")).unwrap_or(0.0),
            })
        })
        .collect()
}

fn parse_queue_records(record: &Map<String, Value>, queue: Queue) -> QueueRecords {
    let fields = queue_fields(queue);
    QueueRecords {
        leaderboard_position: positive_integer(record.get(fields.leaderboard_position)),
        max_rank_season: record
            .get(fields.max_rank_season)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .into(),
        seasons: record
            .get(fields.seasons)
            .and_then(object)
            .into_iter()
            .flatten()
            .filter_map(|(season, value)| {
                parse_rank_record(value).map(|parsed| (season.clone(), parsed))
            })
            .collect(),
    }
}

pub fn parse_profile_response(value: &Value) -> Result<ProfileResponse, R6Error> {
    let record = object(value)
        .ok_or_else(|| R6Error::Decode("Profile response is missing required fields".into()))?;
    for key in ["id", "user_id", "username", "platform", "max_rank_season"] {
        required_nonblank(record, key)
            .ok_or_else(|| R6Error::Decode("Profile response is missing required fields".into()))?;
    }
    let level = non_negative_integer(record.get("level"))
        .ok_or_else(|| R6Error::Decode("Profile response is missing required fields".into()))?;
    record
        .get(queue_fields(Queue::Flex).seasons)
        .and_then(object)
        .ok_or_else(|| R6Error::Decode("Profile response is missing required fields".into()))?;
    let mode_values = record
        .get("season_mode_records")
        .and_then(object)
        .ok_or_else(|| R6Error::Decode("Profile response is missing required fields".into()))?;
    let mut season_mode_records = BTreeMap::new();
    for (season, modes) in mode_values {
        let Some(modes) = object(modes) else { continue };
        let parsed = modes
            .iter()
            .filter_map(|(mode, value)| parse_mode_record(value).map(|entry| (mode.clone(), entry)))
            .collect();
        season_mode_records.insert(season.clone(), parsed);
    }
    let top = record.get("top_operators").and_then(object);
    Ok(ProfileResponse {
        username: record
            .get("username")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .into(),
        level,
        hs: non_negative_number(record.get("hs")).filter(|number| *number <= 100.0),
        flex: parse_queue_records(record, Queue::Flex),
        solo: parse_queue_records(record, Queue::Solo),
        legend_season_records: record
            .get("legend_season_records")
            .and_then(object)
            .into_iter()
            .flatten()
            .filter_map(|(season, value)| {
                parse_legends_record(value).map(|parsed| (season.clone(), parsed))
            })
            .collect(),
        season_mode_records,
        attackers: parse_operators(top.and_then(|value| value.get("attacker"))),
        defenders: parse_operators(top.and_then(|value| value.get("defender"))),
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
    let all_time_peak = match records.seasons.get(&records.max_rank_season) {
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
