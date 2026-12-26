import mapboxgl from 'mapbox-gl';
import { useEffect, useRef, useState } from 'react';
import type { Waypoint } from '../api/client';

const TOKEN_STORAGE_KEY = 'rfoe_mapbox_token';

function getToken(): string {
  return import.meta.env.VITE_MAPBOX_TOKEN || localStorage.getItem(TOKEN_STORAGE_KEY) || '';
}

mapboxgl.accessToken = getToken();

interface MapViewProps {
  origin: { lat: number; lon: number } | null;
  destination: { lat: number; lon: number } | null;
  onOriginChange: (p: { lat: number; lon: number }) => void;
  onDestinationChange: (p: { lat: number; lon: number }) => void;
  route: Waypoint[];
}

export function MapView({ origin, destination, onOriginChange, onDestinationChange, route }: MapViewProps) {
  const mapRef = useRef<mapboxgl.Map | null>(null);
  const originMarkerRef = useRef<mapboxgl.Marker | null>(null);
  const destMarkerRef = useRef<mapboxgl.Marker | null>(null);
  const containerRef = useRef<HTMLDivElement>(null);
  const [tokenReady, setTokenReady] = useState<boolean>(!!getToken());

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

  // Listen for token set from TokenBanner
  useEffect(() => {
    const handler = () => {
      mapboxgl.accessToken = getToken();
      setTokenReady(true);
    };
    window.addEventListener('mapbox-token-set', handler);
    return () => window.removeEventListener('mapbox-token-set', handler);
  }, []);

  useEffect(() => {
    if (!containerRef.current || mapRef.current || !tokenReady) return;
    const map = new mapboxgl.Map({
      container: containerRef.current,
      style: 'https://basemaps.cartocdn.com/gl/dark-matter-gl-style/style.json',
      center: [10.75, 59.91],
      zoom: 2,
    });
    mapRef.current = map;

    map.on('load', () => {
      map.addSource('route', { type: 'geojson', data: { type: 'FeatureCollection', features: [] } });
      map.addLayer({
        id: 'route-line',
        type: 'line',
        source: 'route',
        paint: {
          'line-color': ['get', 'color'],
          'line-width': 3,
          'line-opacity': 0.9,
        },
      });

      // origin marker (green)
      const om = new mapboxgl.Marker({ color: '#4ade80', draggable: true })
        .setLngLat([origin!.lon, origin!.lat])
        .addTo(map);
      om.on('dragend', () => {
        const ll = om.getLngLat();
        onOriginChange({ lat: ll.lat, lon: ll.lng });
      });
      originMarkerRef.current = om;

      // destination marker (red)
      const dm = new mapboxgl.Marker({ color: '#ef4444', draggable: true })
        .setLngLat([destination!.lon, destination!.lat])
        .addTo(map);
      dm.on('dragend', () => {
        const ll = dm.getLngLat();
        onDestinationChange({ lat: ll.lat, lon: ll.lng });
      });
      destMarkerRef.current = dm;
    });

    return () => {
      mapRef.current?.remove();
      mapRef.current = null;
    };
  }, [tokenReady]);

  useEffect(() => {
    const map = mapRef.current;
    if (!map) return;

    if (originMarkerRef.current && origin) {
      originMarkerRef.current.setLngLat([origin.lon, origin.lat]);
    }
    if (destMarkerRef.current && destination) {
      destMarkerRef.current.setLngLat([destination.lon, destination.lat]);
    }

    if (route.length >= 2) {
      const features = route.slice(0, route.length - 1).map((w, i) => {
        const next = route[i + 1];
        return {
          type: 'Feature' as const,
          geometry: {
            type: 'LineString' as const,
            coordinates: [[w.lon, w.lat], [next.lon, next.lat]],
          },
          properties: { color: intensityToColor(w.intensity) },
        };
      });
      const source = map.getSource('route') as mapboxgl.GeoJSONSource;
      source?.setData({ type: 'FeatureCollection', features });

      const bounds = new mapboxgl.LngLatBounds();
      route.forEach((w) => bounds.extend([w.lon, w.lat]));
      map.fitBounds(bounds, { padding: 60, duration: 0 });
    } else {
      const source = map.getSource('route') as mapboxgl.GeoJSONSource;
      source?.setData({ type: 'FeatureCollection', features: [] });
    }
  }, [route, origin, destination]);

  if (!tokenReady) {
    return (
      <div className="map-wrap">
        <div style={{
          width: '100%', height: '100%', background: 'var(--surface-elevated)',
          display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'center',
          color: 'var(--muted-ink)', textAlign: 'center', padding: '2rem',
        }}>
          <div style={{ fontSize: '3rem', marginBottom: '0.75rem' }}>🗺️</div>
          <div style={{ fontWeight: 500 }}>Mapbox token required</div>
          <div style={{ fontSize: '0.875rem', color: 'var(--dim-ink)', marginTop: '0.25rem' }}>
            Add your token in the banner above, or set VITE_MAPBOX_TOKEN in .env and restart.
          </div>
        </div>
      </div>
    );
  }

  return <div className="map-wrap" ref={containerRef as React.Ref<HTMLDivElement>} />;
}
