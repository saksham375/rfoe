/// Criterion benchmarks for the RFOE routing engine.
///
/// Covers:
///   • A* pathfinding across multiple route distances
///   • A* under varying vessel loads (light / medium / heavy)
///   • Per-cell cost pricing (calm vs rough weather)
///   • Pure physics functions (load_factor, weather_penalty)
///
/// To run: `cargo bench -p rfoe-engine`
/// Reports are written to `target/criterion/reports/`.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use h3o::CellIndex;
use rfoe_engine::astar::Router;
use rfoe_engine::cost::{CostModel, WeatherObservation};
use rfoe_engine::grid::lat_lng_to_cell;
use rfoe_engine::weather::SyntheticWeather;

// Canonical waypoints (same as Phase 1 / Phase 2 verification).
const OSLO: (f64, f64) = (59.91, 10.75);
const NYC: (f64, f64) = (40.71, -74.00);
const ROTTERDAM: (f64, f64) = (51.92, 4.48);
const SHANGHAI: (f64, f64) = (31.23, 121.47);
const SINGAPORE: (f64, f64) = (1.35, 103.82);

fn cell(lat: f64, lng: f64) -> CellIndex {
    lat_lng_to_cell(lat, lng).expect("valid lat/lng")
}

fn setup_router(base_burn: f64, load: f64, max_dwt: f64) -> Router<SyntheticWeather> {
    let model = CostModel::new(base_burn, load, max_dwt);
    Router::new(model, SyntheticWeather)
}

/// Oslo → NYC at medium load — the primary acceptance benchmark.
fn bench_route_oslo_nyc(c: &mut Criterion) {
    let router = setup_router(150.0, 50_000.0, 100_000.0);
    let origin = cell(OSLO.0, OSLO.1);
    let dest = cell(NYC.0, NYC.1);
    c.bench_function("route oslo->nyc medium-load synthetic-weather", |b| {
        b.iter(|| router.calculate(black_box(origin), black_box(dest)))
    });
}

/// A* execution under light / medium / heavy loading.
fn bench_route_various_loads(c: &mut Criterion) {
    let origin = cell(OSLO.0, OSLO.1);
    let dest = cell(NYC.0, NYC.1);
    let mut group = c.benchmark_group("route oslo->nyc various-loads");
    for (name, load) in [
        ("light-load 30kt", 30_000.0),
        ("medium-load 50kt", 50_000.0),
        ("heavy-load 90kt", 90_000.0),
    ] {
        group.bench_function(name, |b| {
            let router = setup_router(150.0, load, 100_000.0);
            b.iter(|| router.calculate(black_box(origin), black_box(dest)))
        });
    }
    group.finish();
}

/// A* execution across route distances (short regional → long ocean crossing).
fn bench_route_various_distances(c: &mut Criterion) {
    let model = CostModel::new(150.0, 50_000.0, 100_000.0);
    let router = Router::new(model, SyntheticWeather);
    let origin = cell(OSLO.0, OSLO.1);
    let mut group = c.benchmark_group("route various-distances");
    for (name, dest_pt) in [
        ("rotterdam ~900km", ROTTERDAM),
        ("nyc ~5900km", NYC),
        ("shanghai ~8400km", SHANGHAI),
        ("singapore ~9800km", SINGAPORE),
    ] {
        let dest = cell(dest_pt.0, dest_pt.1);
        group.bench_function(name, |b| {
            b.iter(|| router.calculate(black_box(origin), black_box(dest)))
        });
    }
    group.finish();
}

/// Per-cell cost pricing — calm weather.
fn bench_price_cell_calm(c: &mut Criterion) {
    let model = CostModel::new(150.0, 50_000.0, 100_000.0);
    let cell = cell(OSLO.0, OSLO.1);
    let weather = WeatherObservation::calm();
    c.bench_function("price_cell calm", |b| {
        b.iter(|| model.price_cell(black_box(cell), black_box(&weather)))
    });
}

/// Per-cell cost pricing — rough weather (headwind + high waves).
fn bench_price_cell_rough(c: &mut Criterion) {
    let model = CostModel::new(150.0, 50_000.0, 100_000.0);
    let cell = cell(OSLO.0, OSLO.1);
    let weather = WeatherObservation {
        wind_speed: 20.0,
        wave_height: 4.0,
        sea_state_coefficient: 0.08,
        heading_vs_wind: 0.0,
    };
    c.bench_function("price_cell rough", |b| {
        b.iter(|| model.price_cell(black_box(cell), black_box(&weather)))
    });
}

/// Pure physics functions — load factor and weather penalty.
fn bench_physics(c: &mut Criterion) {
    c.bench_function("load_factor", |b| {
        b.iter(|| {
            rfoe_engine::physics::load_factor(black_box(50_000.0), black_box(100_000.0))
        })
    });
    c.bench_function("weather_penalty", |b| {
        b.iter(|| {
            rfoe_engine::physics::weather_penalty(black_box(15.0), black_box(2.0))
        })
    });
}

criterion_group!(
    benches,
    bench_route_oslo_nyc,
    bench_route_various_loads,
    bench_route_various_distances,
    bench_price_cell_calm,
    bench_price_cell_rough,
    bench_physics
);
criterion_main!(benches);
