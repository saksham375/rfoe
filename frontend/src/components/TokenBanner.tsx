export function TokenBanner() {
  const token = import.meta.env.VITE_MAPBOX_TOKEN;
  if (token) return null;
  return (
    <div className="token-banner">
      <span role="img" aria-label="map">🗺️</span>
      <span>
        Mapbox access token not set. Add{' '}
        <code>VITE_MAPBOX_TOKEN=pk.your_token</code>{' to your '}</span>
      <span>
        <code>.env</code> and restart the dev server to enable the map.
      </span>
    </div>
  );
}
