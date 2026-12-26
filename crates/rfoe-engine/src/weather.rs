/// Weather observations for grid cells.
///
/// The engine needs wind speed, wave height, and a sea-state coefficient for
/// every cell it prices. Observations come from Redis (ingested from a real
/// marine weather API) with a deterministic synthetic fallback so the system
/// never blocks on network.

use crate::cost::WeatherObservation;
use h3o::CellIndex;

/// Trait for reading weather at a cell. Easy to mock in tests.
pub trait WeatherSource: Send + Sync {
    fn weather_at(&self, cell: CellIndex) -> WeatherObservation;
}

/// Synthetic (deterministic) weather field. Always available offline.
///
/// Generates plausible weather as a smooth function of position so that two
/// nearby cells have similar weather, and the field is reproducible.
#[derive(Clone, Debug, Default)]
pub struct SyntheticWeather;

impl WeatherSource for SyntheticWeather {
    fn weather_at(&self, cell: CellIndex) -> WeatherObservation {
        let (lat, _lng) = crate::grid::cell_to_lat_lng(cell).unwrap_or((0.0, 0.0));
        // Smooth spatial variation: weather gets rougher further from the equator.
        let lat_factor = (lat.abs() / 90.0).clamp(0.0, 1.0);
        let wind_speed = 5.0 + lat_factor * 15.0; // 5 .. 20 m/s
        let wave_height = 0.5 + lat_factor * 4.5; // 0.5 .. 5 m
        let sea_state = 0.02 + lat_factor * 0.06; // 0.02 .. 0.08
        // Head-on wind assumption for costing (conservative).
        let heading_vs_wind = 0.0;
        WeatherObservation {
            wind_speed,
            wave_height,
            sea_state_coefficient: sea_state,
            heading_vs_wind,
        }
    }
}

/// A weather source that reads from an in-memory cache (Redis in production).
#[derive(Clone, Debug)]
pub struct CachedWeather<W: WeatherSource> {
    pub primary: W,
    pub fallback: SyntheticWeather,
}

impl<W: WeatherSource> WeatherSource for CachedWeather<W> {
    fn weather_at(&self, cell: CellIndex) -> WeatherObservation {
        let obs = self.primary.weather_at(cell);
        // If the primary reports a sentinel (all zeros) treat as missing and
        // fall back to the synthetic field.
        if obs.wind_speed == 0.0 && obs.wave_height == 0.0 {
            return self.fallback.weather_at(cell);
        }
        obs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_is_deterministic() {
        let cell = crate::grid::lat_lng_to_cell(59.91, 10.75, ).unwrap();
        let a = SyntheticWeather.weather_at(cell);
        let b = SyntheticWeather.weather_at(cell);
        assert_eq!(a.wind_speed, b.wind_speed);
        assert_eq!(a.wave_height, b.wave_height);
    }

    #[test]
    fn fallback_used_when_primary_empty() {
        let primary = EmptyWeather;
        let cached = CachedWeather {
            primary,
            fallback: SyntheticWeather,
        };
        let cell = crate::grid::lat_lng_to_cell(59.91, 10.75).unwrap();
        let obs = cached.weather_at(cell);
        assert!(obs.wind_speed > 0.0 || obs.wave_height > 0.0);
    }

    /// Sentinel source that always reports missing (zero) weather — forces fallback.
    #[derive(Clone, Debug, Default)]
    struct EmptyWeather;

    impl WeatherSource for EmptyWeather {
        fn weather_at(&self, _cell: CellIndex) -> WeatherObservation {
            WeatherObservation::default()
        }
    }
}
