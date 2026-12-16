use std::collections::BTreeMap;

use serde::Deserialize;

use crate::lenient::{Loose, Record};

#[derive(Deserialize)]
pub(crate) struct ConfigWire {
    pub(crate) constants: ConfigConstantsWire,
}

#[derive(Deserialize)]
pub(crate) struct ConfigConstantsWire {
    pub(crate) slugs: ConfigSlugsWire,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct ConfigSlugsWire {
    pub(crate) current_season: Loose<String>,
    pub(crate) ranked_bomb_mode: Loose<String>,
    pub(crate) ranked_solo_bomb_mode: Loose<String>,
}

pub(crate) type ModeRecordsWire = BTreeMap<String, Record<ModeRecordWire>>;
pub(crate) type RankRecordsWire = BTreeMap<String, Record<RankRecordWire>>;

#[derive(Deserialize)]
pub(crate) struct ProfileWire {
    pub(crate) id: String,
    pub(crate) user_id: String,
    pub(crate) username: String,
    pub(crate) platform: String,
    pub(crate) level: f64,
    pub(crate) ranked_season_records: RankRecordsWire,
    #[serde(default)]
    pub(crate) ranked_solo_season_records: Record<RankRecordsWire>,
    pub(crate) season_mode_records: BTreeMap<String, Record<ModeRecordsWire>>,
    #[serde(default)]
    pub(crate) legend_season_records: Record<BTreeMap<String, Record<LegendsRecordWire>>>,
    #[serde(default)]
    pub(crate) max_rank_season: Loose<String>,
    #[serde(default)]
    pub(crate) ranked_solo_max_rank_season: Loose<String>,
    #[serde(default)]
    pub(crate) hs: Loose<f64>,
    #[serde(default)]
    pub(crate) leaderboard_position: Loose<f64>,
    #[serde(default)]
    pub(crate) ranked_solo_leaderboard_position: Loose<f64>,
    #[serde(default)]
    pub(crate) top_operators: Record<TopOperatorsWire>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct RankRecordWire {
    pub(crate) season: Loose<String>,
    pub(crate) rank: Loose<String>,
    pub(crate) max_rank: Loose<String>,
    pub(crate) rank_points: Loose<f64>,
    pub(crate) max_rank_points: Loose<f64>,
    pub(crate) rank_position: Loose<f64>,
    pub(crate) max_rank_position: Loose<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct LegendsRecordWire {
    pub(crate) season: Loose<String>,
    pub(crate) rank: Loose<String>,
    pub(crate) max_rank: Loose<String>,
    pub(crate) rank_points: Loose<f64>,
    pub(crate) max_rank_points: Loose<f64>,
    pub(crate) position: Loose<f64>,
    pub(crate) max_position: Loose<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct ModeRecordWire {
    pub(crate) season: Loose<String>,
    pub(crate) mode: Loose<String>,
    pub(crate) wins: Loose<f64>,
    pub(crate) losses: Loose<f64>,
    pub(crate) kills: Loose<f64>,
    pub(crate) deaths: Loose<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct TopOperatorsWire {
    pub(crate) attacker: Loose<Vec<Record<OperatorWire>>>,
    pub(crate) defender: Loose<Vec<Record<OperatorWire>>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct OperatorWire {
    pub(crate) operator: Loose<String>,
    pub(crate) rounds_played: Loose<f64>,
}
