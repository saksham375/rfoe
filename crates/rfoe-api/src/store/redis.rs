/// Weather grid persisted in Redis.
///
/// Key: `weather:{h3_index}`  ->  JSON `WeatherObservation`
/// TTL: 6 hours (PRD risk mitigation: stale weather data).
///
/// `RedisWeatherSource` implements the engine's sync `WeatherSource` trait by
/// doing blocking Redis reads. On a cache miss (or Redis outage) it falls back
/// to the deterministic synthetic field so the optimizer never stalls.

use h3o::CellIndex;
use rfoe_engine::cost::WeatherObservation;
use rfoe_engine::weather::WeatherSource;
use redis::Client;
use serde::{Deserialize, Serialize};

const WEATHER_TTL_SECONDS: u64 = 6 * 60 * 60; // 6 hours

fn key_for(cell: CellIndex) -> String {
    format!("weather:{}", cell)
}

/// Sync weather source backed by Redis with synthetic fallback.
#[derive(Clone, Debug)]
pub struct RedisWeatherSource {
    pub client: Client,
    pub fallback: rfoe_engine::weather::SyntheticWeather,
}

impl WeatherSource for RedisWeatherSource {
    fn weather_at(&self, cell: CellIndex) -> WeatherObservation {
        let mut con = match self.client.get_connection() {
            Ok(c) => c,
            Err(_) => return self.fallback.weather_at(cell),
        };
        let key = key_for(cell);
        let cached: Option<String> = redis::cmd("GET").arg(&key).query(&mut con).ok().flatten();
        match cached {
            Some(json) => serde_json::from_str(&json).unwrap_or_else(|_| self.fallback.weather_at(cell)),
            None => self.fallback.weather_at(cell),
        }
    }
}

/// Write weather for a cell (used by the ingestion job).
pub fn write_weather(client: &Client, cell: CellIndex, obs: &WeatherObservation) {
    let Ok(mut con) = client.get_connection() else { return };
    let key = key_for(cell);
    let json = serde_json::to_string(obs).unwrap();
    let _: () = redis::cmd("SETEX")
        .arg(&key)
        .arg(WEATHER_TTL_SECONDS)
        .arg(&json)
        .query(&mut con)
        .unwrap_or_default();
}

#[derive(Serialize, Deserialize)]
pub struct WeatherPayload {
    pub wind_speed: f64,
    pub wave_height: f64,
    pub sea_state_coefficient: f64,
    pub heading_vs_wind: f64,
}

impl From<&WeatherObservation> for WeatherPayload {
    fn from(o: &WeatherObservation) -> Self {
        WeatherPayload {
            wind_speed: o.wind_speed,
            wave_height: o.wave_height,
            sea_state_coefficient: o.sea_state_coefficient,
            heading_vs_wind: o.heading_vs_wind,
        }
    }
}

impl From<WeatherPayload> for WeatherObservation {
    fn from(p: WeatherPayload) -> Self {
        WeatherObservation {
            wind_speed: p.wind_speed,
            wave_height: p.wave_height,
            sea_state_coefficient: p.sea_state_coefficient,
            heading_vs_wind: p.heading_vs_wind,
        }
    }
}
