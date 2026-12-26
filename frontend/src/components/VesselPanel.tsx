import type { Vessel } from '../api/client';

interface VesselPanelProps {
  vessels: Vessel[];
  selected: string | null;
  onSelect: (id: string | null) => void;
}

function typeKey(type: string) {
  const t = type.toLowerCase();
  if (t.includes('tanker')) return 'type-tanker';
  if (t.includes('bulk')) return 'type-bulk';
  if (t.includes('contain')) return 'type-container';
  return '';
}

export function VesselPanel({ vessels, selected, onSelect }: VesselPanelProps) {
  return (
    <section className="card">
      <h3 className="label">Vessel registry</h3>
      <div className="vessel-list">
        {vessels.length === 0 ? (
          <div className="muted">No vessels registered. Add one via POST /v1/vessels.</div>
        ) : (
          vessels.map((v) => {
            const isSelected = selected === v.vessel_id;
            const loadPct = ((v.current_load / v.max_deadweight) * 100).toFixed(0);
            return (
              <div
                key={v.vessel_id}
                className={`vessel-item ${isSelected ? 'selected' : ''}`}
                onClick={() => onSelect(v.vessel_id)}
              >
                <div className="vessel-info">
                  <div className="vessel-type">{v.vessel_type}</div>
                  <div className="vessel-meta">
                    {v.base_burn_rate.toFixed(0)} L/nm • {v.current_load.toLocaleString()} / {v.max_deadweight.toLocaleString()} DWT ({loadPct}%)
                  </div>
                </div>
                <span className={`vessel-badge ${typeKey(v.vessel_type)}`}>{v.vessel_type}</span>
              </div>
            );
          })
        )}
      </div>
    </section>
  );
}
