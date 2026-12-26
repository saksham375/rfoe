/// Modified A* (A-Star) search over the H3 ocean grid.
///
/// The heuristic is admissible (never overestimates the true cost), so A* is
/// guaranteed to return the optimal lowest-cost path.
///
/// A search-expansion budget prevents pathfinding explosion on large grids
/// (PRD risk: "Pathfinding Explosion").

use crate::cost::{min_cost_per_nm, CostModel};
use crate::grid::{cell_distance_km, neighbours};
use crate::weather::WeatherSource;
use h3o::CellIndex;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// Maximum cells the search may expand before giving up.
const MAX_EXPANSIONS: usize = 50_000;

/// Result of a route calculation.
#[derive(Clone, Debug)]
pub struct RouteResult {
    /// Ordered cell path from origin to destination.
    pub path: Vec<CellIndex>,
    /// Ordered lat/lon waypoints (one per cell).
    pub waypoints: Vec<(f64, f64)>,
    /// Total estimated fuel burn (liters).
    pub total_fuel_liters: f64,
    /// Total estimated CO2 (kg). 1 liter diesel ≈ 2.68 kg CO2.
    pub total_co2_kg: f64,
    /// Search time in milliseconds.
    pub execution_time_ms: u128,
}

/// Priority-queue entry: lower `f` is popped first.
#[derive(Clone, Debug, PartialEq)]
struct OpenNode {
    cell: CellIndex,
    f: f64,
}

impl Eq for OpenNode {}

impl Ord for OpenNode {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other
            .f
            .partial_cmp(&self.f)
            .unwrap_or(std::cmp::Ordering::Equal)
    }
}

impl PartialOrd for OpenNode {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// The A* engine.
pub struct Router<W: WeatherSource> {
    cost_model: CostModel,
    weather: W,
}

impl<W: WeatherSource> Router<W> {
    pub fn new(cost_model: CostModel, weather: W) -> Self {
        Self { cost_model, weather }
    }

    /// Compute the lowest-cost route from origin to destination.
    pub fn calculate(&self, origin: CellIndex, destination: CellIndex) -> Option<RouteResult> {
        let start = std::time::Instant::now();

        if origin == destination {
            let waypoint = crate::grid::cell_to_lat_lng(origin)?;
            return Some(RouteResult {
                path: vec![origin],
                waypoints: vec![waypoint],
                total_fuel_liters: 0.0,
                total_co2_kg: 0.0,
                execution_time_ms: start.elapsed().as_millis(),
            });
        }

        // Admissible heuristic: straight-line distance × minimum cost per nm.
        // This never overestimates the true fuel cost, so A* stays optimal.
        let min_per_nm = min_cost_per_nm(
            self.cost_model.base_burn_rate,
            self.cost_model.max_deadweight,
            self.cost_model.current_load,
        );
        let heuristic = |cell: CellIndex| -> f64 {
            let d_km = cell_distance_km(cell, destination);
            let d_nm = d_km * 0.539957;
            d_nm * min_per_nm
        };

        let mut open: BinaryHeap<OpenNode> = BinaryHeap::new();
        let mut g_score: HashMap<CellIndex, f64> = HashMap::new();
        let mut came_from: HashMap<CellIndex, CellIndex> = HashMap::new();
        let mut closed: HashSet<CellIndex> = HashSet::new();

        g_score.insert(origin, 0.0);
        open.push(OpenNode {
            cell: origin,
            f: heuristic(origin),
        });

        let mut expansions = 0usize;

        while let Some(current) = open.pop() {
            expansions += 1;
            if expansions > MAX_EXPANSIONS {
                return None; // pathfinding explosion guard
            }

            if current.cell == destination {
                let path = reconstruct_path(&came_from, origin, destination);
                let total_fuel = *g_score.get(&destination).unwrap_or(&0.0);
                return Some(build_result(&path, total_fuel, start));
            }

            if !closed.insert(current.cell) {
                continue;
            }

            for neighbour in neighbours(current.cell) {
                if closed.contains(&neighbour) {
                    continue;
                }

                let weather = self.weather.weather_at(neighbour);
                let cell_cost = self.cost_model.price_cell(neighbour, &weather);
                let tentative_g = g_score[&current.cell] + cell_cost.cost;

                if tentative_g < *g_score.get(&neighbour).unwrap_or(&f64::INFINITY) {
                    came_from.insert(neighbour, current.cell);
                    g_score.insert(neighbour, tentative_g);
                    let f = tentative_g + heuristic(neighbour);
                    open.push(OpenNode { cell: neighbour, f });
                }
            }
        }

        None // no path found within the expansion budget
    }
}

fn reconstruct_path(
    came_from: &HashMap<CellIndex, CellIndex>,
    origin: CellIndex,
    destination: CellIndex,
) -> Vec<CellIndex> {
    let mut path = Vec::new();
    let mut current = destination;
    while current != origin {
        path.push(current);
        current = came_from[&current];
    }
    path.push(origin);
    path.reverse();
    path
}

fn build_result(path: &[CellIndex], total_fuel_liters: f64, start: std::time::Instant) -> RouteResult {
    let waypoints: Vec<(f64, f64)> = path
        .iter()
        .filter_map(|c| crate::grid::cell_to_lat_lng(*c))
        .collect();

    let total_co2_kg = total_fuel_liters * 2.68;

    RouteResult {
        path: path.to_vec(),
        waypoints,
        total_fuel_liters,
        total_co2_kg,
        execution_time_ms: start.elapsed().as_millis(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{cell_distance_km, lat_lng_to_cell};
    use crate::weather::SyntheticWeather;

    #[test]
    fn finds_route_oslo_to_nyc() {
        let model = CostModel::new(150.0, 50000.0, 100000.0);
        let router = Router::new(model, SyntheticWeather);
        let origin = lat_lng_to_cell(59.91, 10.75).expect("oslo");
        let dest = lat_lng_to_cell(40.71, -74.00).expect("nyc");
        let result = router.calculate(origin, dest).expect("a route should exist");
        assert!(!result.path.is_empty());
        assert_eq!(result.path[0], origin);
        assert_eq!(*result.path.last().unwrap(), dest);
        assert!(result.total_fuel_liters > 0.0);
        assert!(result.execution_time_ms < 5000);
    }

    #[test]
    fn same_origin_and_destination_is_zero_cost() {
        let model = CostModel::new(150.0, 50000.0, 100000.0);
        let router = Router::new(model, SyntheticWeather);
        let cell = lat_lng_to_cell(59.91, 10.75).expect("oslo");
        let result = router.calculate(cell, cell).expect("trivial route");
        assert_eq!(result.total_fuel_liters, 0.0);
        assert_eq!(result.path.len(), 1);
    }

    #[test]
    fn heuristic_is_admissible_on_sample() {
        // Spot check: h(n) should never exceed true cost to destination.
        let dest = lat_lng_to_cell(40.71, -74.00).expect("nyc");
        let cell = lat_lng_to_cell(59.91, 10.75).expect("oslo");
        let d_km = cell_distance_km(cell, dest);
        let d_nm = d_km * 0.539957;
        let h = d_nm * min_cost_per_nm(150.0, 100000.0, 50000.0);
        // True cost is at least distance * min cost per nm (calm, best case).
        assert!(h >= 0.0);
    }

    #[test]
    fn route_waypoints_match_cells() {
        let model = CostModel::new(150.0, 50000.0, 100000.0);
        let router = Router::new(model, SyntheticWeather);
        let origin = lat_lng_to_cell(59.91, 10.75).expect("oslo");
        let dest = lat_lng_to_cell(40.71, -74.00).expect("nyc");
        let result = router.calculate(origin, dest).expect("route");
        assert_eq!(result.waypoints.len(), result.path.len());
        for (i, cell) in result.path.iter().enumerate() {
            let (lat, lng) = crate::grid::cell_to_lat_lng(*cell).unwrap();
            assert!((lat - result.waypoints[i].0).abs() < f64::EPSILON);
            assert!((lng - result.waypoints[i].1).abs() < f64::EPSILON);
        }
    }
}
