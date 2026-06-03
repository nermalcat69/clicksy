<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { Chart, registerables } from 'chart.js';
  import { api } from '$lib/api';
  import { fmtF, CHART_DEFAULTS } from '$lib/utils';

  Chart.register(...registerables);

  let data: any = null;
  let history: any[] = [];
  let canvas: HTMLCanvasElement;
  let chart: Chart | null = null;
  let interval: ReturnType<typeof setInterval>;

  async function load() {
    [data, history] = await Promise.all([api.typing(), api.historyDay()]);
    renderChart();
  }

  function renderChart() {
    if (!canvas || !history.length) return;
    chart?.destroy();
    const active = history.filter(d => d.average_wpm > 0);
    if (!active.length) return;
    chart = new Chart(canvas, {
      type: 'line',
      data: {
        labels: active.map(d => new Date(d.timestamp * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })),
        datasets: [
          {
            label: 'Avg WPM',
            data: active.map(d => d.average_wpm),
            borderColor: CHART_DEFAULTS.color.purple,
            backgroundColor: 'rgba(167,139,250,0.08)',
            fill: true, tension: 0.4, pointRadius: 0, borderWidth: 1.5,
          },
          {
            label: 'Max WPM',
            data: active.map(d => d.max_wpm),
            borderColor: CHART_DEFAULTS.color.orange,
            backgroundColor: 'transparent',
            fill: false, tension: 0.4, pointRadius: 0, borderWidth: 1.5,
          },
        ],
      },
      options: {
        responsive: true, maintainAspectRatio: false,
        interaction: { mode: 'index', intersect: false },
        plugins: {
          legend: { labels: { color: CHART_DEFAULTS.tick, font: { family: 'JetBrains Mono', size: 11 }, boxWidth: 12 } },
        },
        scales: {
          x: { grid: { color: CHART_DEFAULTS.grid }, ticks: { color: CHART_DEFAULTS.tick, maxTicksLimit: 8, font: { size: 10 } } },
          y: { grid: { color: CHART_DEFAULTS.grid }, ticks: { color: CHART_DEFAULTS.tick, font: { size: 10 } }, title: { display: true, text: 'WPM', color: CHART_DEFAULTS.tick } },
        },
      },
    });
  }

  onMount(() => { load(); interval = setInterval(load, 15_000); });
  onDestroy(() => { clearInterval(interval); chart?.destroy(); });
</script>

<div class="page-header"><h1>Typing</h1></div>

{#if !data}
  <div class="loading">Loading…</div>
{:else}
  <div class="grid grid-4" style="margin-bottom:20px">
    <div class="card">
      <div class="card-title">Current WPM</div>
      <div class="wpm-live">{Math.round(data.current_wpm ?? 0)}</div>
      <div class="stat-sub">live, 60s window</div>
    </div>
    <div class="card">
      <div class="card-title">Today Avg</div>
      <div class="stat-big accent3">{fmtF(data.avg_wpm_today)}</div>
      <div class="stat-sub">WPM</div>
    </div>
    <div class="card">
      <div class="card-title">All-time Peak</div>
      <div class="stat-big accent">{fmtF(data.highest_wpm_ever)}</div>
      <div class="stat-sub">WPM</div>
    </div>
    <div class="card">
      <div class="card-title">Fastest Day</div>
      <div class="stat-big accent2">{(data.fastest_day_keys ?? 0).toLocaleString()}</div>
      <div class="stat-sub">keys in one day</div>
    </div>
  </div>

  <div class="card">
    <div class="card-title">WPM — today</div>
    <div class="chart-wrap-tall">
      <canvas bind:this={canvas}></canvas>
    </div>
    {#if !history.filter(d => d.average_wpm > 0).length}
      <div style="color:var(--muted);font-size:11px;padding:20px 0;text-align:center">No typing activity recorded yet today</div>
    {/if}
  </div>
{/if}
