import { useEffect, useState } from 'react';
import { useVessels } from './hooks/useVessels';
import { useOptimize, type OptimizeRouteRequest, type OptimizeRouteResponse } from './hooks/useOptimize';
import type { Vessel } from './api/client';
import { MapView } from './components/MapView';
import { VesselPanel } from './components/VesselPanel';
import { LoadSlider } from './components/LoadSlider';
import { RouteStats } from './components/RouteStats';
import { TokenBanner } from './components/TokenBanner';

const DEFAULT_ORIGIN = { lat: 59.91, lon: 10.75 };   // Oslo
const DEFAULT_DESTINATION = { lat: 40.71, lon: -74.00 }; // New York

export default function App() {
  const { data: vessels, isLoading: vesselsLoading } = useVessels();
  const optimize = useOptimize();
  const [vessel, setVessel] = useState<Vessel | null>(null);
  const [origin, setOrigin] = useState<{ lat: number; lon: number } | null>(null);
  const [destination, setDestination] = useState<{ lat: number; lon: number } | null>(null);
  const [load, setLoad] = useState<number>(50000);
  const [route, setRoute] = useState<OptimizeRouteResponse | null>(null);

  // Sensible defaults so the map isn't empty on first load
  useEffect(() => {
    if (!origin) setOrigin(DEFAULT_ORIGIN);
    if (!destination) setDestination(DEFAULT_DESTINATION);
  }, [origin, destination]);

  // Golden Path: auto-select the first vessel once it loads so the Oslo → NYC
  // route + heatmap render on first paint with zero clicks. A recruiter can
  // open the app and immediately see results.
  useEffect(() => {
    if (vesselsLoading || vessel !== null) return;
    const list = vessels || [];
    if (list.length === 0) return;
    setVessel(list[0]);
  }, [vesselsLoading, vessel, vessels]);

  // Seed load from the selected vessel's current_load
  useEffect(() => {
    if (vessel) setLoad(vessel.current_load);
  }, [vessel]);

  // Re-optimize whenever vessel / origin / destination / load changes (debounced)
  useEffect(() => {
    if (!vessel || !origin || !destination) return;
    const req: OptimizeRouteRequest = {
      vessel_id: vessel.vessel_id,
      origin,
      destination,
      target_speed: 14.5,
      current_load: load,
    };
    const id = window.setTimeout(() => optimize.mutate(req), 250);
    return () => window.clearTimeout(id);
  }, [vessel, origin, destination, load, optimize]);

  useEffect(() => {
    if (optimize.data) setRoute(optimize.data);
  }, [optimize.data]);

  const activeVessel = (vessels || []).find((v: Vessel) => v.vessel_id === vessel?.vessel_id) ?? null;

  return (
    <div className="app">
      <TokenBanner />
      <div className="app-body">
        <aside className="panel">
          <h2>RFOE</h2>
          <VesselPanel
            vessels={vesselsLoading ? [] : (vessels || [])}
            selected={activeVessel?.vessel_id ?? null}
            onSelect={(id) => setVessel((vessels || []).find((v) => v.vessel_id === id) ?? null)}
          />
          <LoadSlider vessel={activeVessel} value={load} onChange={setLoad} />
          <RouteStats data={route} vessel={activeVessel} />
          {optimize.isPending && <div className="muted">Optimizing route…</div>}
          {optimize.error && <div className="error">Error: {optimize.error.message}</div>}
        </aside>
        <main className="map-wrap">
          <MapView
            origin={origin}
            destination={destination}
            onOriginChange={setOrigin}
            onDestinationChange={setDestination}
            route={route?.waypoints || []}
          />
        </main>
      </div>
    </div>
  );
}
