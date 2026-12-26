# RFOE Frontend — Route & Fuel Optimization Visualizer

React + TypeScript + Vite + Leaflet + OpenStreetMap frontend for the RFOE backend.

Part of the **Route & Fuel Optimization Engine** portfolio project. See the
root [`README.md`](../README.md) for the executive summary, architecture,
benchmarks, and quickstart.

## What it does

* Renders draggable origin/destination markers on OpenStreetMap (defaults: Oslo → NYC)
* `POST /v1/optimize/route` via TanStack Query, debounced re-optimize on load
  changes
* Paints the route as per-segment fuel-intensity gradient (green → yellow →
  red) — true per-cell cost, not position-based color
* Vessel registry panel, load slider, route statistics (fuel, CO₂, exec time)
* No API keys or tokens required — Leaflet + OpenStreetMap works out of the box

## Quickstart

```bash
cd frontend
cp .env.example .env
npm install
npm run dev        # http://localhost:5173
npm run build      # production static output → dist/
```

The dev server proxies API calls to `http://localhost:8080` (set
`VITE_API_BASE` in `.env`). With `docker-compose up`, the nginx container serves
the build and proxies `/api`, `/v1`, `/api-docs`, `/swagger-ui` to `rfoe-api:8080`.

## Design system

Built on `../DESIGN.md` (prismdata.com dark tokens) adopted verbatim — dark
surfaces, accent colors, spacing scale, and component styles are consistent
across `VesselPanel`, `LoadSlider`, `RouteStats`, `MapView`.

## Components

| Component | Purpose |
|---|---|
| `App.tsx` | Orchestrates vessel/origin/destination/load → route (Golden Path: auto-selects first vessel) |
| `MapView.tsx` | Draggable markers + per-segment colored polyline layer (Leaflet + OpenStreetMap) |
| `VesselPanel.tsx` | Vessel registry list + selection |
| `LoadSlider.tsx` | Debounced vessel-load slider triggering re-optimize |
| `RouteStats.tsx` | Fuel / CO₂ / execution-time readout |
| `TokenBanner.tsx` | Empty (no token needed — kept for compatibility) |
