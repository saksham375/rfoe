import type { Vessel } from '../api/client';

interface LoadSliderProps {
  vessel: Vessel | null;
  value: number;
  onChange: (v: number) => void;
}

export function LoadSlider({ vessel, value, onChange }: LoadSliderProps) {
  const max = vessel ? vessel.max_deadweight : 100000;
  const min = 0;
  const pct = vessel ? ((value / max) * 100).toFixed(0) : '0';

  return (
    <section className="card">
      <h3 className="label">Vessel load</h3>
      <div className="slider-label-row">
        <span>Min (0 DWT)</span>
        <span>Max DWT</span>
      </div>
      <input
        type="range"
        min={min}
        max={max}
        step={1000}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
      />
      <div className="load-value">
        {value.toLocaleString()} tonnes DWT ({pct}% of max)
      </div>
    </section>
  );
}
