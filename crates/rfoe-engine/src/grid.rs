/// H3 hexagonal geospatial grid for ocean routing.
///
/// The ocean is discretized into H3 hex cells. A* operates on cell centres;
/// adjacent cells are neighbours in the H3 grid.

use h3o::{CellIndex, LatLng, Resolution};

/// Resolution used for the ocean grid.
///
/// Resolution 5 gives cells of roughly 5 km diameter — coarse enough for fast
/// A* searches, fine enough for meaningful ocean routing.
pub const GRID_RESOLUTION: u8 = 5;

/// Convert a lat/lon point to its containing H3 cell.
pub fn lat_lng_to_cell(lat: f64, lng: f64) -> Option<CellIndex> {
    let ll = LatLng::new(lat, lng).ok()?;
    let resolution = Resolution::try_from(GRID_RESOLUTION).ok()?;
    Some(ll.to_cell(resolution))
}

/// Convert an H3 cell back to its centre (lat, lng).
pub fn cell_to_lat_lng(cell: CellIndex) -> Option<(f64, f64)> {
    let ll: LatLng = cell.into();
    Some((ll.lat(), ll.lng()))
}

/// Haversine great-circle distance between two H3 cells, in kilometres.
pub fn cell_distance_km(a: CellIndex, b: CellIndex) -> f64 {
    let la: LatLng = a.into();
    let lb: LatLng = b.into();
    la.distance_km(lb)
}

/// The H3 neighbours of a cell (the ring of radius 1, excluding the cell itself).
pub fn neighbours(cell: CellIndex) -> Vec<CellIndex> {
    cell.grid_disk_safe(1)
        .filter(|c| *c != cell)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oslo_cell_converts_back() {
        let cell = lat_lng_to_cell(59.91, 10.75).expect("oslo should geocode");
        let (lat, lng) = cell_to_lat_lng(cell).expect("cell should reverse-geocode");
        assert!((lat - 59.91).abs() < 0.1);
        assert!((lng - 10.75).abs() < 0.1);
    }

    #[test]
    fn neighbours_count_is_six() {
        let cell = lat_lng_to_cell(59.91, 10.75).expect("oslo");
        let ns = neighbours(cell);
        assert_eq!(ns.len(), 6);
        assert!(!ns.contains(&cell));
    }

    #[test]
    fn distance_is_symmetric() {
        let a = lat_lng_to_cell(59.91, 10.75).expect("oslo");
        let b = lat_lng_to_cell(40.71, -74.00).expect("nyc");
        let d1 = cell_distance_km(a, b);
        let d2 = cell_distance_km(b, a);
        assert!((d1 - d2).abs() < f64::EPSILON);
        assert!(d1 > 0.0);
    }
}
