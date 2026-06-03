const BASE = 'http://127.0.0.1:8421/api';

async function get<T>(path: string): Promise<T> {
  const r = await fetch(`${BASE}${path}`);
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export const api = {
  stats:        () => get<any>('/stats'),
  keyboard:     () => get<any>('/keyboard'),
  typing:       () => get<any>('/typing'),
  mouse:        () => get<any>('/mouse'),
  battery:      () => get<any>('/battery'),
  uptime:       () => get<any>('/uptime'),
  sessions:     () => get<any>('/sessions'),
  achievements: () => get<any>('/achievements'),
  historyDay:   () => get<any[]>('/history/day'),
  historyWeek:  () => get<any[]>('/history/week'),
  historyMonth: () => get<any[]>('/history/month'),
  historyYear:  () => get<any[]>('/history/year'),
};
