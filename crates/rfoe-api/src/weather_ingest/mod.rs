/// Weather ingestion: fetch real marine weather from Open-Meteo, cache in Redis
/// with a TTL, and expose a read-through source for the optimizer.
///
/// Open-Meteo's marine endpoint is free and requires no API key:
/// https://api.open-meteo.com/v1/marine

use crate::store::redis::{RedisWeatherSource, write_weather};
use h3o::CellIndex;
use rfoe_engine::cost::WeatherObservation;
use rfoe_engine::grid::lat_lng_to_cell;
use rfoe_engine::weather::{SyntheticWeather, WeatherSource};
use redis::Client;
use serde::Deserialize;

/// The Open-Meteo marine endpoint.
const OPEN_METEO_URL: &str = "https://api.open-meteo.com/v1/marine";

/// Fetched hourly weather series from Open-Meteo.
#[derive(Debug, Deserialize)]
struct OpenMeteoResponse {
    hourly: OpenMeteoHourly,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoHourly {
    time: Vec<String>,
    wind_speed_10m: Option<Vec<f64>>,
    wave_height: Option<Vec<f64>>,
    wind_direction_10m: Option<Vec<f64>>,
    ocean_current_velocity: Option<Vec<f64>>,
}

/// The live weather service. Holds the Redis client and orchestrates ingestion.
#[derive(Clone, Debug)]
pub struct WeatherService {
    pub client: Client,
}

impl WeatherService {
    pub fn new(client: Client) -> Self {
        Self { client }
    }

    /// Read weather for a cell: Redis cache first, synthetic fallback always.
    pub fn weather_at(&self, cell: CellIndex) -> WeatherObservation {
        let source = RedisWeatherSource {
            client: self.client.clone(),
            fallback: SyntheticWeather,
        };
        source.weather_at(cell)
    }

    /// Fetch the latest marine weather for a lat/lon, write it into Redis under
    /// the containing H3 cell, and return the observation.
    pub async fn ingest_for_point(&self, lat: f64, lng: f64) -> Result<WeatherObservation, anyhow::Error> {
        let cell = lat_lng_to_cell(lat, lng).ok_or_else(|| anyhow::anyhow!("cannot geocode {lat},{lng}"))?;
        let obs = fetch_openmeteo(lat, lng).await?;
        write_weather(&self.client, cell, &obs);
        Ok(obs)
    }

    /// Pre-populate Redis weather for a bounding box of cells (used at startup
    /// or by a background job so the optimizer has warm data).
    pub async fn warm_region(&self, min_lat: f64, min_lng: f64, max_lat: f64, max_lng: f64) -> Result<usize, anyhow::Error> {
        let mut count = 0usize;
        // Sample a grid of points across the region rather than every cell.
        let lat_steps = 8;
        let lng_steps = 8;
        for i in 0..=lat_steps {
            let lat = min_lat + (max_lat - min_lat) * (i as f64 / lat_steps as f64);
            for j in 0..=lng_steps {
                let lng = min_lng + (max_lng - min_lng) * (j as f64 / lng_steps as f64);
                let _ = self.ingest_for_point(lat, lng).await;
                count += 1;
            }
        }
        Ok(count)
    }
}

/// Call Open-Meteo marine and convert the latest hour to an observation.
async fn fetch_openmeteo(lat: f64, lng: f64) -> Result<WeatherObservation, anyhow::Error> {
    let url = format!(
        "{}?latitude={}&longitude={}&hourly=wave_height,wind_speed_10m,wind_direction_10m,ocean_current_velocity&forecast_days=1",
        OPEN_METEO_URL, lat, lng
    );
    let resp: OpenMeteoResponse = reqwest::get(&url).await?.error_for_status()?.json().await?;

    let wind = resp
        .hourly
        .wind_speed_10m
        .and_then(|v| v.last().copied())
        .unwrap_or(5.0);
    let wave = resp
        .hourly
        .wave_height
        .and_then(|v| v.last().copied())
        .unwrap_or(0.5);
    // Conservative: assume vessel heads into the wind (angle_of_attack = 0).
    let heading_vs_wind = 0.0;
    // Derive a sea-state coefficient from wave height.
    let sea_state_coefficient = (0.02 + (wave / 10.0).clamp(0.0, 0.06)).clamp(0.02, 0.1);

    Ok(WeatherObservation {
        wind_speed: wind,
        wave_height: wave,
        sea_state_coefficient,
        heading_vs_wind,
    })
}
