import type { Vessel } from '../api/client';
import type { OptimizeRouteResponse } from '../hooks/useOptimize';

interface RouteStatsProps {
  data: OptimizeRouteResponse | null;
  vessel: Vessel | null;
}

export function RouteStats({ data, vessel }: RouteStatsProps) {
  return (
    <section className="card">
      <h3 className="label">Route analysis</h3>
      <div className="stats-row">
        <div className="stat-card">
          <div className="stat-number">
            {data ? data.total_fuel_estimate.toLocaleString(undefined, {
              maximumFractionDigits: 0,
            }) : '—'}
          </div>
          <div className="stat-label">Fuel (L)</div>
        </div>
        <div className="stat-card">
          <div className="stat-number">
            {data ? data.total_co2_estimate.toLocaleString(undefined, {
              maximumFractionDigits: 0,
            }) : '—'}
          </div>
          <div className="stat-label">CO₂ (kg)</div>
        </div>
        <div className="stat-card">
          <div className="stat-number">{data ? data.execution_time_ms : '—'}</div>
          <div className="stat-label">Exec (ms)</div>
        </div>
        <div className="stat-card">
          <div className="stat-number" style={{ fontSize: '1.25rem' }}>
            {vessel ? vessel.vessel_type : '—'}
          </div>
          <div className="stat-label">Vessel</div>
        </div>
      </div>
    </section>
  );
}
