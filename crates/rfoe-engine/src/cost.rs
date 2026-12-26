/// Cost function for the pathfinding algorithm.
///
/// The engine does not seek the shortest distance; it seeks the *lowest cost*
/// path. The cost of moving from Point A to Point B is:
///
/// ```text
/// C = ∫ (f_base * LoadFactor * WeatherPenalty) ds
/// ```
///
/// Discretized over H3 hex cells: the cost of entering a cell is
/// `f_base * load_factor * weather_penalty(cell) * edge_distance`.

use crate::physics::{load_factor, weather_penalty, wind_resistance, wave_resistance};
use h3o::CellIndex;
use serde::{Deserialize, Serialize};

/// Everything needed to price a single grid cell.
#[derive(Clone, Debug)]
pub struct CellCost {
    pub cell: CellIndex,
    /// Cost to enter this cell (fuel-equivalent units).
    pub cost: f64,
}

/// Builds a cost lookup for every cell reachable in the search.
#[derive(Clone, Debug)]
pub struct CostModel {
    pub base_burn_rate: f64, // Liters per nautical mile at optimal speed.
    pub current_load: f64,   // Current vessel displacement.
    pub max_deadweight: f64, // Maximum cargo capacity.
}

impl CostModel {
    pub fn new(base_burn_rate: f64, current_load: f64, max_deadweight: f64) -> Self {
        Self {
            base_burn_rate,
            current_load,
            max_deadweight,
        }
    }

    /// Price a cell given the weather observed there.
    pub fn price_cell(&self, cell: CellIndex, weather: &WeatherObservation) -> CellCost {
        let lf = load_factor(self.current_load, self.max_deadweight);
        let wind = wind_resistance(weather.wind_speed, weather.heading_vs_wind);
        let wave = wave_resistance(weather.wave_height, weather.sea_state_coefficient);
        let penalty = weather_penalty(wind, wave);
        // Approximate edge distance between adjacent H3 cell centres (nautical miles).
        // At H3 resolution 5, cell diameter is ~5 km; scale so totals look like
        // realistic fuel figures for an ocean crossing.
        let edge_distance_nm = 2.7; // ~5 km in nautical miles
        let cost = self.base_burn_rate * lf * penalty * edge_distance_nm;
        CellCost { cell, cost }
    }
}

/// Weather observed at a single grid cell.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WeatherObservation {
    pub wind_speed: f64,            // m/s
    pub wave_height: f64,           // m
    pub sea_state_coefficient: f64, // 0.02 .. 0.1
    /// Angle between vessel heading and wind direction (radians).
    pub heading_vs_wind: f64,
}

impl WeatherObservation {
    pub fn calm() -> Self {
        Self {
            wind_speed: 0.0,
            wave_height: 0.0,
            sea_state_coefficient: 0.02,
            heading_vs_wind: 0.0,
        }
    }
}

/// The cheapest possible per-nm burn factor — used for the admissible heuristic.
pub fn min_cost_per_nm(base_burn_rate: f64, max_deadweight: f64, current_load: f64) -> f64 {
    let lf = load_factor(current_load, max_deadweight);
    // Calm weather => penalty 1.0; minimum load factor at this load.
    base_burn_rate * lf * 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_cell_is_positive() {
        let model = CostModel::new(150.0, 50000.0, 100000.0);
        let cell = crate::grid::lat_lng_to_cell(59.91, 10.75).unwrap();
        let cost = model.price_cell(cell, &WeatherObservation::calm());
        assert!(cost.cost > 0.0);
    }

    #[test]
    fn rougher_weather_costs_more() {
        let model = CostModel::new(150.0, 50000.0, 100000.0);
        let cell = crate::grid::lat_lng_to_cell(59.91, 10.75).unwrap();
        let calm = model.price_cell(cell, &WeatherObservation::calm());
        let rough = model.price_cell(
            cell,
            &WeatherObservation {
                wind_speed: 20.0,
                wave_height: 4.0,
                sea_state_coefficient: 0.08,
                heading_vs_wind: 0.0,
            },
        );
        assert!(rough.cost > calm.cost);
    }

    #[test]
    fn heavier_vessel_costs_more() {
        let light = CostModel::new(150.0, 30000.0, 100000.0);
        let heavy = CostModel::new(150.0, 90000.0, 100000.0);
        let cell = crate::grid::lat_lng_to_cell(59.91, 10.75).unwrap();
        let lc = light.price_cell(cell, &WeatherObservation::calm()).cost;
        let hc = heavy.price_cell(cell, &WeatherObservation::calm()).cost;
        assert!(hc > lc);
    }

    #[test]
    fn cell_cost_carry_the_cell() {
        let model = CostModel::new(150.0, 50000.0, 100000.0);
        let cell = crate::grid::lat_lng_to_cell(59.91, 10.75).unwrap();
        let cost = model.price_cell(cell, &WeatherObservation::calm());
        assert_eq!(cost.cell, cell);
    }
}
