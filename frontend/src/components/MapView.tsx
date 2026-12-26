import { MapContainer, TileLayer, Marker, Popup, Polyline, useMap } from 'react-leaflet';
import 'leaflet/dist/leaflet.css';
import type { Waypoint } from '../api/client';

// --- color helpers (green → yellow → red) ---
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const intensityToColor = (i: number) => {
  const t = Math.max(0, Math.min(1, i));
  if (t < 0.5) {
    // green (74,222,128) → amber (245,158,11)
    const s = t * 2;
    return `rgb(${Math.round(lerp(74, 245, s))},${Math.round(lerp(222, 158, s))},${Math.round(lerp(128, 11, s))})`;
  }
  // amber (245,158,11) → red (239,68,68)
  const s = (t - 0.5) * 2;
  return `rgb(${Math.round(lerp(245, 239, s))},${Math.round(lerp(158, 68, s))},${Math.round(lerp(11, 68, s))})`;
};

interface MapViewProps {
  origin: { lat: number; lon: number } | null;
  destination: { lat: number; lon: number } | null;
  onOriginChange: (p: { lat: number; lon: number }) => void;
  onDestinationChange: (p: { lat: number; lon: number }) => void;
  route: Waypoint[];
}

// Fit map bounds to route after load
const FitBounds = ({ bounds }: { bounds: [[number, number], [number, number]] }) => {
  const map = useMap();
  map.fitBounds(bounds as [number, number][], { padding: [60, 60] });
  return null;
};

// Build route coordinates with per-segment colors
const buildSegments = (route: Waypoint[]) => {
  const segments: { color: string; coords: [number, number][] }[] = [];
  for (let i = 0; i < route.length - 1; i++) {
    segments.push({
      color: intensityToColor(route[i].intensity),
      coords: [[route[i].lat, route[i].lon], [route[i + 1].lat, route[i + 1].lon]],
    });
  }
  return segments;
};

// Calculate bounds for fitBounds
const computeBounds = (
  origin: { lat: number; lon: number },
  destination: { lat: number; lon: number },
  route: Waypoint[],
): [[number, number], [number, number]] => {
  const lats = [origin.lat, destination.lat];
  const lons = [origin.lon, destination.lon];
  route.forEach((w) => {
    lats.push(w.lat);
    lons.push(w.lon);
  });
  return [
    [Math.min(...lats), Math.min(...lons)],
    [Math.max(...lats), Math.max(...lons)],
  ];
};

export function MapView({ origin, destination, onOriginChange, onDestinationChange, route }: MapViewProps) {
  if (!origin || !destination) {
    return (
      <div className="map-wrap">
        <div style={{
          width: '100%', height: '100%', background: 'var(--surface-elevated)',
          display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'center',
          color: 'var(--muted-ink)', textAlign: 'center', padding: '2rem',
        }}>
          <div style={{ fontSize: '3rem', marginBottom: '0.75rem' }}>🗺️</div>
          <div style={{ fontWeight: 500 }}>Map loading…</div>
        </div>
      </div>
    );
  }

  const segments = buildSegments(route);
  const bounds = computeBounds(origin, destination, route);

  return (
    <div className="map-wrap">
      <MapContainer
        zoom={4}
        style={{ height: '100%', width: '100%' }}
      >
        <TileLayer
          url="https://{s}.tile.openstreetmap.org/{z}/{x}/{y}.png"
          attribution='&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a> contributors'
        />

        <FitBounds bounds={bounds} />

        {/* Origin marker (green) */}
        <Marker
          position={[origin.lat, origin.lon]}
          draggable
          eventHandlers={{
            moveend: (e: any) => {
              const pos = e.target.getLatLng();
              onOriginChange({ lat: pos.lat, lon: pos.lng });
            },
          }}
        >
          <Popup>Origin (Oslo)</Popup>
        </Marker>

        {/* Destination marker (red) */}
        <Marker
          position={[destination.lat, destination.lon]}
          draggable
          eventHandlers={{
            moveend: (e: any) => {
              const pos = e.target.getLatLng();
              onDestinationChange({ lat: pos.lat, lon: pos.lng });
            },
          }}
        >
          <Popup>Destination (New York)</Popup>
        </Marker>

        {/* Route polyline segments with per-segment fuel intensity colors */}
        {segments.map((seg, i) => (
          <Polyline key={i} positions={seg.coords} color={seg.color} weight={4} opacity={0.9} />
        ))}
      </MapContainer>
    </div>
  );
}
