<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { api } from '$lib/api';
  import { fmtF, fmtNum, fmtTs } from '$lib/utils';

  let data: any = null;
  let interval: ReturnType<typeof setInterval>;

  function healthColor(pct: number | null | undefined): string {
    const p = pct ?? 100;
    if (p > 80) return 'var(--accent)';
    if (p > 60) return 'var(--warning)';
    return 'var(--danger)';
  }

  onMount(() => {
    const load = async () => { data = await api.battery(); };
    load();
    interval = setInterval(load, 300_000);
  });
  onDestroy(() => clearInterval(interval));
</script>

<div class="page-header"><h1>Battery</h1></div>

{#if !data}
  <div class="loading">Loading…</div>
{:else if !data.latest}
  <div class="offline">
    <div>No battery data yet</div>
    <div style="font-size:11px;color:var(--muted)">Daemon samples every 5 minutes</div>
  </div>
{:else}
  {@const b = data.latest}
  <div class="grid grid-4">
    <div class="card">
      <div class="card-title">Charge</div>
      <div class="stat-big accent">{fmtF(b.charge_percent)}%</div>
      <div class="bat-bar-outer" style="margin-top:10px">
        <div class="bat-bar-inner" style="width:{b.charge_percent ?? 0}%;background:{(b.charge_percent ?? 100) > 20 ? 'var(--accent)' : 'var(--danger)'}"></div>
      </div>
    </div>
    <div class="card">
      <div class="card-title">Health</div>
      <div class="stat-big" style="color:{healthColor(b.health_percent)}">{fmtF(b.health_percent)}%</div>
      <div class="bat-bar-outer" style="margin-top:10px">
        <div class="bat-bar-inner" style="width:{b.health_percent ?? 0}%;background:{healthColor(b.health_percent)}"></div>
      </div>
    </div>
    <div class="card">
      <div class="card-title">Cycle Count</div>
      <div class="stat-big accent2">{fmtNum(b.cycle_count)}</div>
      <div class="stat-sub">Apple recommends &lt; 1000</div>
    </div>
    <div class="card">
      <div class="card-title">Power Source</div>
      <div class="stat-big accent3" style="font-size:18px">{b.is_charging ? '⚡ AC Adapter' : '🔋 Battery'}</div>
      <div class="stat-sub">sampled {fmtTs(b.timestamp)}</div>
    </div>
  </div>
{/if}
