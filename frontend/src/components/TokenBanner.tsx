import { useState, useEffect } from 'react';

const TOKEN_STORAGE_KEY = 'rfoe_mapbox_token';

export function TokenBanner() {
  const envToken = import.meta.env.VITE_MAPBOX_TOKEN;
  const [token, setTokenState] = useState<string>(envToken || '');
  const [showInput, setShowInput] = useState(!envToken);
  const [inputValue, setInputValue] = useState('');

  // Load saved token from localStorage on mount
  useEffect(() => {
    if (!envToken) {
      const saved = localStorage.getItem(TOKEN_STORAGE_KEY);
      if (saved) setTokenState(saved);
    }
  }, [envToken]);

  const handleSave = (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = inputValue.trim();
    if (trimmed.startsWith('pk.')) {
      localStorage.setItem(TOKEN_STORAGE_KEY, trimmed);
      setTokenState(trimmed);
      window.dispatchEvent(new Event('mapbox-token-set'));
    }
    setShowInput(false);
  };

  const hasToken = envToken || token;

  if (hasToken) return null;

  return (
    <div className="token-banner">
      <span role="img" aria-label="map">🗺️</span>
      <span>
        Mapbox access token not set. Get a free token at{' '}
        <a href="https://account.mapbox.com/access-tokens/" target="_blank" rel="noopener noreferrer">
          account.mapbox.com
        </a>
      </span>
      {showInput ? (
        <form onSubmit={handleSave} style={{ marginTop: '0.5rem', display: 'flex', gap: '0.5rem', alignItems: 'center', flexWrap: 'wrap' }}>
          <input
            type="text"
            placeholder="pk.your_mapbox_token"
            value={inputValue}
            onChange={(e) => setInputValue(e.target.value)}
            style={{ flex: 1, minWidth: '200px', padding: '0.4rem', borderRadius: '0.375rem', border: '1px solid var(--border-color)', background: 'var(--surface)' }}
            autoComplete="off"
          />
          <button
            type="submit"
            disabled={!inputValue.startsWith('pk.')}
            style={{ padding: '0.4rem 0.8rem', borderRadius: '0.375rem', border: 'none', background: 'var(--accent)', color: 'white', cursor: inputValue.startsWith('pk.') ? 'pointer' : 'not-allowed', fontWeight: 500 }}
          >
            Save
          </button>
          <button
            type="button"
            onClick={() => setShowInput(false)}
            style={{ padding: '0.4rem 0.8rem', borderRadius: '0.375rem', border: '1px solid var(--border-color)', background: 'transparent', cursor: 'pointer' }}
          >
            Skip
          </button>
        </form>
      ) : (
        <button
          onClick={() => setShowInput(true)}
          style={{ marginLeft: '0.5rem', padding: '0.25rem 0.6rem', borderRadius: '0.375rem', border: '1px solid var(--border-color)', background: 'transparent', cursor: 'pointer', fontSize: '0.875rem' }}
        >
          Add token
        </button>
      )}
    </div>
  );
}
