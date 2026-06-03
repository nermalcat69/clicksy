export function fmtNum(n: number | null | undefined): string {
  if (n == null || n === 0) return '—';
  return n.toLocaleString();
}

export function fmtF(f: number | null | undefined, decimals = 1): string {
  if (f == null || f === 0) return '—';
  return f.toFixed(decimals);
}

export function fmtDuration(secs: number | null | undefined): string {
  if (!secs) return '—';
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  const s = secs % 60;
  if (h > 0) return `${h}h ${String(m).padStart(2,'0')}m`;
  if (m > 0) return `${m}m ${String(s).padStart(2,'0')}s`;
  return `${s}s`;
}

export function fmtTs(ts: number | null | undefined): string {
  if (!ts) return '—';
  return new Date(ts * 1000).toLocaleString();
}

export function fmtTime(ts: number): string {
  return new Date(ts * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

export function fmtDate(ts: number): string {
  return new Date(ts * 1000).toLocaleDateString([], { month: 'short', day: 'numeric' });
}

export const CHART_DEFAULTS = {
  color: {
    green:  '#4ade80',
    blue:   '#38bdf8',
    purple: '#a78bfa',
    orange: '#fb923c',
  },
  grid: '#1e1e1e',
  tick: '#555',
};
