<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { Chart, registerables } from 'chart.js';
  import { api } from '$lib/api';
  import { fmtNum, CHART_DEFAULTS } from '$lib/utils';

  Chart.register(...registerables);

  let data: any = null;
  let month: any[] = [];
  let canvas: HTMLCanvasElement;
  let chart: Chart | null = null;
  let interval: ReturnType<typeof setInterval>;

  async function load() {
    [data, month] = await Promise.all([api.mouse(), api.historyMonth()]);
    renderChart();
  }

  function renderChart() {
    if (!canvas || !month.length) return;
    chart?.destroy();
    chart = new Chart(canvas, {
      type: 'bar',
      data: {
        labels: month.map(d => d.date.slice(5)),
        datasets: [
          { label: 'Left Clicks',  data: month.map(d => d.left_clicks),  backgroundColor: 'rgba(56,189,248,0.5)', borderColor: CHART_DEFAULTS.color.blue,   borderWidth: 1, stack: 'a' },
          { label: 'Right Clicks', data: month.map(d => d.right_clicks), backgroundColor: 'rgba(167,139,250,0.5)', borderColor: CHART_DEFAULTS.color.purple, borderWidth: 1, stack: 'a' },
        ],
      },
      options: {
        responsive: true, maintainAspectRatio: false,
        plugins: { legend: { labels: { color: CHART_DEFAULTS.tick, font: { family: 'JetBrains Mono', size: 11 }, boxWidth: 12 } } },
        scales: {
          x: { stacked: true, grid: { color: CHART_DEFAULTS.grid }, ticks: { color: CHART_DEFAULTS.tick, font: { size: 10 } } },
          y: { stacked: true, grid: { color: CHART_DEFAULTS.grid }, ticks: { color: CHART_DEFAULTS.tick, font: { size: 10 } } },
        },
      },
    });
  }

  onMount(() => { load(); interval = setInterval(load, 60_000); });
  onDestroy(() => { clearInterval(interval); chart?.destroy(); });
</script>

<div class="page-header"><h1>Mouse &amp; Trackpad</h1></div>

{#if !data}
  <div class="loading">Loading…</div>
{:else}
  <div class="grid grid-4" style="margin-bottom:20px">
    <div class="card">
      <div class="card-title">Left Clicks (lifetime)</div>
      <div class="stat-big accent2">{fmtNum(data.total_left_clicks)}</div>
      <div class="stat-sub">today: {fmtNum(data.today_left_clicks)}</div>
    </div>
    <div class="card">
      <div class="card-title">Right Clicks (lifetime)</div>
      <div class="stat-big accent3">{fmtNum(data.total_right_clicks)}</div>
      <div class="stat-sub">today: {fmtNum(data.today_right_clicks)}</div>
    </div>
    <div class="card">
      <div class="card-title">Total Clicks</div>
      <div class="stat-big">{fmtNum((data.total_left_clicks ?? 0) + (data.total_right_clicks ?? 0))}</div>
    </div>
    <div class="card">
      <div class="card-title">Scroll (lifetime)</div>
      <div class="stat-big accent">{fmtNum(Math.round(data.total_scroll ?? 0))}</div>
      <div class="stat-sub">units · today: {fmtNum(Math.round(data.today_scroll ?? 0))}</div>
    </div>
  </div>

  <div class="card">
    <div class="card-title">Daily Clicks — last 30 days</div>
    <div class="chart-wrap-tall">
      <canvas bind:this={canvas}></canvas>
    </div>
  </div>
{/if}
