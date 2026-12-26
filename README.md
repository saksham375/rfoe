# RFOE — Route & Fuel Optimization Engine

A portfolio-grade, distributed maritime route-optimization system that finds
the cheapest (fuel-minimizing) ocean route between any two ports, accounting for
vessel physics (load, burn rate), sea state and weather — rendered as a live,
color-coded fuel-intensity heatmap on Mapbox.

> **One-line pitch:** "I built a high-performance route optimizer that calculates
> optimal shipping paths in under 1 ms and visualizes real fuel cost on a map."

---

## Executive Summary (Recruiter Layer — 30 seconds)

Most portfolio projects are CRUD apps. RFOE is a **distributed, observable,
mathematically-grounded simulation system** built end to end:

* **Rust A\* engine** on an H3 hexagonal grid with a physics-based cost function
  `C = ∫ (f_base · LoadFactor · WeatherPenalty) ds`.
* **Dual-protocol API**: Axum REST (`:8080`) + tonic gRPC (`:50051`), sharing
  one state layer (Postgres + Redis).
* **React + Vite + Mapbox GL JS** frontend: draggable origin/destination,
  vessel-load slider, true per-segment fuel-intensity gradient (green→yellow→red).
* **Production-grade ops**: multi-stage Docker, `docker-compose` stack with
  Prometheus + Grafana, OpenTelemetry (OTLP) tracing, Criterion.rs benchmarks.
* **Verified performance**: Oslo → NYC route in **628.6 µs** — ~3,000× faster
  than the 2 s requirement (proof: interactive Criterion reports in `docs/benchmarks/`).

---

## Architecture Diagram

```mermaid
flowchart TD
    Client[React + Vite + Mapbox GL JS — :5173 / :80]
    REST[REST API — Axum — :8080]
    GRPC[gRPC API — tonic — :50051]
    Engine[A* Router · H3 grid · physics cost function (rfoe-engine)]
    PG[(PostgreSQL — vessels)]
    RD[(Redis — weather cache)]
    OTEL[OpenTelemetry — OTLP → :4317]
    Prom[Prometheus :9090]
    Grafana[Grafana :3000]

    Client -->|fetch / POST| REST
    Client -->|tonic binary| GRPC
    REST --> Engine
    GRPC --> Engine
    Engine --> PG
    Engine --> RD
    REST -.->|traces| OTEL
    GRPC -.->|traces| OTEL
    OTEL --> Prom
    Prom --> Grafana
```

Text-only version for terminals:

```
React + Mapbox (:5173 / :80)
      │ fetch/POST  (REST :8080)
      ▼
┌───────────────┐      ┌──────────────────┐
│   Axum REST   │─────►│  A* Router       │
│  Swagger UI   │      │  H3 grid + cost  │
│   :8080       │      │  (rfoe-engine)   │
└───────────────┘      └─────────┬────────┘
      │ tonic binary (gRPC :50051)│
      ▼                           │ POSTGRES (vessels)
┌───────────────┐                 │ REDIS (weather cache)
│   tonic gRPC  │─────────────────┴──────────┐
│  :50051       │                              │
└───────────────┘                              │
      │ traces (OTLP :4317)                    │
      ▼                                        │
┌───────────────┐      ┌──────────┐   ┌──────┐
│ OpenTelemetry │─────►│Prometheus│───►│Grafana│
│   collector   │      │  :9090   │   │ :3000│
└───────────────┘      └──────────┘   └──────┘
```

---

## Benchmark Results (Criterion.rs)

Requirement: A* pathfinding execution time **< 2.0 s**.
Result: **PASSED** — every route completes in under 1 ms.

| Benchmark | Median | vs Requirement |
|---|---|---|
| Oslo → NYC (medium load, synthetic weather) | 628.6 µs | ~3,182× faster |
| Oslo → NYC (light load, 30 kt) | 637.8 µs | ~3,136× faster |
| Oslo → NYC (medium load, 50 kt) | 640.9 µs | ~3,120× faster |
| Rotterdam (~900 km) | 103.7 µs | ~19,286× faster |
| NYC (~5,900 km) | 628.8 µs | ~3,181× faster |
| Shanghai (~8,400 km) | 829.6 µs | ~2,411× faster |
| Singapore (~9,800 km, longest) | 988.2 µs | ~2,024× faster |
| price_cell (calm weather) | 3.03 ns | — |
| price_cell (rough weather) | 3.73 ns | — |
| load_factor | 701 ps | — |
| weather_penalty | 542 ps | — |

### Interactive proof (recruiter-clickable)

The full interactive Criterion HTML reports are checked into the repo under
`docs/benchmarks/` so you can open them in any browser — no `cargo` needed:

* `docs/benchmarks/route-oslo-nyc-medium-load-synthetic-weather/report/index.html`
* `docs/benchmarks/route-various-distances/report/index.html`
* `docs/benchmarks/price-cell-calm/report/index.html`
* `docs/benchmarks/price-cell-rough/report/index.html`
* `docs/benchmarks/load-factor/report/index.html`
* `docs/benchmarks/weather-penalty/report/index.html`

Source: `crates/rfoe-engine/benches/engine_bench.rs` · Summary: `BENCHMARK_RESULTS.md`

---

## Quickstart — One Command

Docker Compose launches the **entire observable stack** (Postgres, Redis, API,
frontend, Prometheus, Grafana):

```bash
# 1. Clone / enter the repo
cd rfoe

# 2. Start everything
docker-compose up --build

# 3. Open the app
open http://localhost          # frontend (Mapbox visualizer)
open http://localhost:8080/swagger-ui   # REST docs
open http://localhost:3000     # Grafana (admin / admin)
open http://localhost:9090     # Prometheus
```

**Golden Path demo (zero clicks):** the API seeds 4 default vessels on first
start, and the frontend auto-selects the first one — the Oslo → NYC route and
fuel-intensity heatmap render immediately on first paint. The only manual step
is a free Mapbox token (paste it into the in-app TokenBanner, or set
`VITE_MAPBOX_TOKEN` in `frontend/.env` — get one at
https://account.mapbox.com/access-tokens/).

Ports exposed: REST `8080` · gRPC `50051` · Frontend `80` · Prometheus `9090` ·
Grafana `3000` · Postgres `5432` · Redis `6379`.

### Local development (no Docker)

```bash
# Terminal 1 — Postgres + Redis (Homebrew on macOS)
brew services start postgresql@19
brew services start redis
createdb rfoe   # if the database doesn't exist yet

# Terminal 2 — API
cd crates/rfoe-api
DATABASE_URL=postgres://rfoe:rfoe@localhost:5432/rfoe \
  REDIS_URL=redis://localhost:6379 \
  cargo run

# Terminal 3 — Frontend
cd frontend
cp .env.example .env
# add your Mapbox token to .env, then:
npm install
npm run dev      # http://localhost:5173
```

### Netlify Deployment (Frontend Only)

Netlify hosts the React + Vite frontend for free. The Rust backend must be
deployed separately (Render, Fly.io, Railway, etc.) and the frontend points to
it via `VITE_API_BASE`.

#### Step 1: Deploy the Backend First

Your Rust API must be live before the frontend can work:
- **Render**: Follow `render.yaml` blueprint instructions
- **Fly.io**: Follow `fly.toml` instructions
- Verify: `curl https://your-api-host.com/healthz`

#### Step 2: Connect to Netlify

1. Go to https://app.netlify.com
2. **Add new site** → **Import an existing project**
3. Select repository: `saksham375/rfoe`
4. Branch: `master`
5. Netlify auto-detects `netlify.toml`:
   - Build command: `cd frontend && npm install && npm run build`
   - Publish directory: `frontend/dist`
6. Click **Deploy site**

#### Step 3: Set Environment Variables

In Netlify dashboard: **Site settings → Environment variables**

| Variable | Value |
|----------|-------|
| `VITE_API_BASE` | `https://your-backend-url.com` |
| `VITE_MAPBOX_TOKEN` | `pk.your_token_here` |

Get a free Mapbox token at: https://account.mapbox.com/access-tokens/

#### Step 4: Verify

Open your Netlify URL (e.g., `https://rfoe-frontend.netlify.app`):
- Map loads without errors
- Oslo → NYC route renders automatically (Golden Path, zero clicks)
- Route stats show fuel / CO₂ estimates
- Load slider triggers re-optimization

---

---

## API Reference

### REST (Axum, `:8080`)

| Method | Endpoint | Description |
|---|---|---|
| `GET` | `/healthz` | Health check |
| `GET` | `/v1/vessels` | List vessels |
| `POST` | `/v1/vessels` | Create a vessel |
| `GET` | `/v1/vessels/{vessel_id}` | Get a vessel |
| `POST` | `/v1/optimize/route` | Optimize a route (returns waypoints + fuel/CO₂ estimates) |
| `GET` | `/api-docs/openapi.json` | Raw OpenAPI spec |
| `GET` | `/swagger-ui` | Interactive Swagger docs |

### gRPC (tonic, `:50051`)

Service `RouteOptimization` with RPCs: `OptimizeRoute`, `GetVessel`,
`ListVessels`, `CreateVessel`, `Health`. See `proto/rfoe.proto`.

Request shape for route optimization:
```json
{
  "vessel_id": "<uuid>",
  "origin": { "lat": 59.91, "lon": 10.75 },
  "destination": { "lat": 40.71, "lon": -74.00 },
  "target_speed": 14.5,
  "current_load": 50000.0
}
```

Response includes per-segment waypoints with `intensity` (true per-cell fuel
cost) so the frontend can paint the green→yellow→red gradient.

---

## Tech Stack

| Layer | Technology |
|---|---|
| Routing engine | Rust · A\* · H3 hexagonal grid (`h3o`) |
| REST API | Axum 0.8 · tower-http CORS |
| gRPC API | tonic 0.12 · prost 0.13 |
| Database | PostgreSQL 16 (sqlx) |
| Cache / weather | Redis 7 |
| Observability | OpenTelemetry 0.33 (OTLP/gRPC) · Prometheus · Grafana |
| Frontend | React + TypeScript + Vite · Mapbox GL JS · TanStack Query |
| Container | multi-stage Docker · docker-compose · fly.toml |
| Benchmarking | Criterion.rs |

---

## Repo Structure

```
rfoe/
├── README.md                      # this file
├── .gitignore
├── Cargo.toml                     # Rust workspace root
├── Cargo.lock
├── docker-compose.yml             # one-command full stack
├── fly.toml                       # Fly.io deployment
├── BENCHMARK_RESULTS.md           # Criterion results summary
├── SUBSTEP_3_2_SUMMARY.md         # gRPC + OpenTelemetry notes
├── DESIGN.md                      # frontend design tokens (prismdata.com dark)
├── monitoring/prometheus.yml      # Prometheus scrape config
├── docs/benchmarks/               # interactive Criterion HTML reports
├── crates/
│   ├── rfoe-engine/               # A* + cost model + H3 grid + benchmarks
│   └── rfoe-api/                  # REST + gRPC server, Postgres/Redis stores
│       ├── Dockerfile             # multi-stage Rust build
│       ├── proto/rfoe.proto       # gRPC service definition
│       ├── build.rs               # tonic-build codegen
│       └── src/
│           ├── main.rs            # OTLP tracing + dual Axum/gRPC server
│           ├── grpc/service.rs    # RouteService with #[tracing::instrument]
│           └── store/postgres.rs  # vessels + default-vessel seeding
└── frontend/                      # Vite + React + TS Mapbox visualizer
    ├── Dockerfile                 # Vite build → nginx static server
    ├── .env.example               # copy to .env, add Mapbox token
    └── src/
        ├── App.tsx                # Golden Path: auto-selects first vessel
        ├── components/            # MapView, VesselPanel, LoadSlider, RouteStats, TokenBanner
        └── hooks/                 # useOptimize, useVessels (TanStack Query)
```

---

## Project Phases

* **Phase 1 — Core engine & API:** Rust A\* router, cost function, Postgres/Redis
  data layer, REST API, 20/20 math unit tests, Swagger/OpenAPI docs.
* **Phase 2 — Frontend:** React + Vite + Mapbox, draggable endpoints, vessel
  registry, load slider with debounced re-optimize, true per-segment intensity
  heatmap, TanStack Query, DESIGN.md design system.
* **Phase 3 — Production & scale:** Criterion.rs benchmarks (~3,000× faster than
  spec), tonic gRPC + OpenTelemetry OTLP tracing, dual-protocol server,
  multi-stage Docker, `docker-compose` + Prometheus/Grafana, `fly.toml`.

All three phases complete and verified.
