use std::io::{self, Read};

use r6_client::{ConfigResponse, Platform, Queue, normalise_profile, parse_profile_response};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let season = args
        .next()
        .ok_or("Usage: profile <season> [solo|duo|flex]")?;
    let queue = args
        .next()
        .map(|value| Queue::parse(&value).ok_or("Unknown queue"))
        .transpose()?;
    let config = ConfigResponse {
        current_season: season,
        ranked_bomb_mode: "ranked-bomb".into(),
        ranked_solo_bomb_mode: "ranked-solo-bomb".into(),
    };
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    let value = serde_json::from_str(&input)?;
    let response = parse_profile_response(&value)?;
    let profile = normalise_profile(Platform::Pc, &response, &config, queue)?;
    print!("{}", renderer::render(&profile));
    Ok(())
}
