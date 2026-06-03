<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { Chart, registerables } from 'chart.js';
  import { api } from '$lib/api';
  import { fmtF, fmtNum, fmtTs, CHART_DEFAULTS } from '$lib/utils';

  Chart.register(...registerables);

  let data: any = null;

  function healthColor(pct: number | null | undefined): string {
    const p = pct ?? 100;
    if (p > 80) return 'var(--accent)';
    if (p > 60) return 'var(--warning)';
    return 'var(--danger)';
  }
  let canvas: HTMLCanvasElement;
  let chart: Chart | null = null;
  let interval: ReturnType<typeof setInterval>;

  async function load() {
    data = await api.battery();
    renderChart();
  }

  function renderChart() {
    if (!canvas || !data?.history?.length) return;
    chart?.destroy();
    const h = data.history;
    chart = new Chart(canvas, {
      type: 'line',
      data: {
        labels: h.map((d: any) => new Date(d.timestamp * 1000).toLocaleDateString([], { month: 'short', day: 'numeric' })),
        datasets: [
          {
            label: 'Health %',
            data: h.map((d: any) => d.health_percent),
            borderColor: CHART_DEFAULTS.color.green,
            backgroundColor: 'rgba(74,222,128,0.08)',
            fill: true, tension: 0.3, pointRadius: 0, borderWidth: 1.5,
            yAxisID: 'y',
          },
          {
            label: 'Charge %',
            data: h.map((d: any) => d.charge_percent),
            borderColor: CHART_DEFAULTS.color.blue,
            backgroundColor: 'transparent',
            fill: false, tension: 0.3, pointRadius: 0, borderWidth: 1.5,
            yAxisID: 'y',
          },
        ],
      },
      options: {
        responsive: true, maintainAspectRatio: false,
        interaction: { mode: 'index', intersect: false },
        plugins: { legend: { labels: { color: CHART_DEFAULTS.tick, font: { family: 'JetBrains Mono', size: 11 }, boxWidth: 12 } } },
        scales: {
          x: { grid: { color: CHART_DEFAULTS.grid }, ticks: { color: CHART_DEFAULTS.tick, maxTicksLimit: 10, font: { size: 10 } } },
          y: { min: 0, max: 100, grid: { color: CHART_DEFAULTS.grid }, ticks: { color: CHART_DEFAULTS.tick, font: { size: 10 }, callback: (v: any) => v + '%' } },
        },
      },
    });
  }

  onMount(() => { load(); interval = setInterval(load, 300_000); });
  onDestroy(() => { clearInterval(interval); chart?.destroy(); });
</script>

<div class="page-header"><h1>Battery</h1></div>

{#if !data}
  <div class="loading">Loading…</div>
{:else if !data.latest}
  <div class="offline"><div>No battery data yet</div><div style="font-size:11px;color:var(--muted)">Daemon samples every 5 minutes</div></div>
{:else}
  {@const b = data.latest}
  <div class="grid grid-4" style="margin-bottom:20px">
    <div class="card">
      <div class="card-title">Charge</div>
      <div class="stat-big accent">{fmtF(b.charge_percent)}%</div>
      <div class="bat-bar-outer" style="margin-top:10px">
        <div class="bat-bar-inner" style="width:{b.charge_percent ?? 0}%;background:{(b.charge_percent ?? 100) > 20 ? 'var(--accent)' : 'var(--danger)'}"></div>
      </div>
      {#if b.is_charging}<div class="pill charging" style="margin-top:8px;width:fit-content">⚡ Charging</div>{/if}
    </div>
    <div class="card">
      <div class="card-title">Health</div>
      <div class="stat-big" style="color:{healthColor(b.health_percent)}">
        {fmtF(b.health_percent)}%
      </div>
      <div class="bat-bar-outer" style="margin-top:10px">
        <div class="bat-bar-inner" style="width:{b.health_percent ?? 0}%;background:{(b.health_percent ?? 100) > 80 ? 'var(--accent)' : 'var(--warning)'}"></div>
      </div>
    </div>
    <div class="card">
      <div class="card-title">Cycle Count</div>
      <div class="stat-big accent2">{fmtNum(b.cycle_count)}</div>
      <div class="stat-sub">Apple recommends &lt; 1000</div>
    </div>
    <div class="card">
      <div class="card-title">Max Capacity</div>
      <div class="stat-big accent3">{fmtF(b.max_capacity_wh)} Wh</div>
      <div class="stat-sub">sampled {fmtTs(b.timestamp)}</div>
    </div>
  </div>

  <div class="card">
    <div class="card-title">Battery health &amp; charge — last 30 days</div>
    <div class="chart-wrap-tall">
      <canvas bind:this={canvas}></canvas>
    </div>
    {#if !data.history?.length}
      <div style="color:var(--muted);font-size:11px;padding:20px 0;text-align:center">History builds up over time (sampled every 5 min)</div>
    {/if}
  </div>
{/if}
