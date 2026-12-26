/* API types mirroring the Rust models in crates/rfoe-api/src/models.rs.
   Keeping them in sync with the backend contract is how we avoid drift. */

export interface GeoPoint {
  lat: number;
  lon: number;
}

export interface Vessel {
  vessel_id: string;
  vessel_type: string;
  base_burn_rate: number;
  max_deadweight: number;
  current_load: number;
}

export interface CreateVessel {
  vessel_type: string;
  base_burn_rate: number;
  max_deadweight: number;
  current_load: number;
}

export interface Waypoint {
  lat: number;
  lon: number;
  intensity: number;
}

export interface OptimizeRouteRequest {
  vessel_id: string;
  origin: GeoPoint;
  destination: GeoPoint;
  target_speed: number;
  current_load?: number;
}

export interface OptimizeRouteResponse {
  route_id: string;
  total_fuel_estimate: number;
  total_co2_estimate: number;
  waypoints: Waypoint[];
  execution_time_ms: number;
}

export interface Health {
  status: string;
  service: string;
}

const API_BASE = (import.meta.env.VITE_API_BASE as string) || 'http://localhost:8080';

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${API_BASE}${path}`, {
    headers: { 'Content-Type': 'application/json', ...(init?.headers || {}) },
    ...init,
  });
  if (!res.ok) {
    const body = await res.text().catch(() => '');
    throw new Error(`${res.status} ${res.statusText}${body ? ': ' + body : ''}`);
  }
  return res.json();
}

export const api = {
  getVessels: () => request<Vessel[]>('/v1/vessels'),
  createVessel: (body: CreateVessel) =>
    request<Vessel>('/v1/vessels', { method: 'POST', body: JSON.stringify(body) }),
  optimizeRoute: (body: OptimizeRouteRequest) =>
    request<OptimizeRouteResponse>('/v1/optimize/route', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
};
