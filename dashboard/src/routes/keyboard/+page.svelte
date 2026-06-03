<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { Chart, registerables } from 'chart.js';
  import { api } from '$lib/api';
  import { fmtNum, fmtDate, CHART_DEFAULTS } from '$lib/utils';

  Chart.register(...registerables);

  let data: any = null;
  let month: any[] = [];
  let canvas: HTMLCanvasElement;
  let chart: Chart | null = null;
  let interval: ReturnType<typeof setInterval>;

  async function load() {
    [data, month] = await Promise.all([api.keyboard(), api.historyMonth()]);
    renderChart();
  }

  function renderChart() {
    if (!canvas || !month.length) return;
    chart?.destroy();
    chart = new Chart(canvas, {
      type: 'bar',
      data: {
        labels: month.map(d => d.date.slice(5)), // MM-DD
        datasets: [{
          label: 'Keys',
          data: month.map(d => d.keys),
          backgroundColor: 'rgba(74,222,128,0.4)',
          borderColor: CHART_DEFAULTS.color.green,
          borderWidth: 1,
        }],
      },
      options: {
        responsive: true, maintainAspectRatio: false,
        plugins: { legend: { display: false } },
        scales: {
          x: { grid: { color: CHART_DEFAULTS.grid }, ticks: { color: CHART_DEFAULTS.tick, font: { size: 10 } } },
          y: { grid: { color: CHART_DEFAULTS.grid }, ticks: { color: CHART_DEFAULTS.tick, font: { size: 10 } } },
        },
      },
    });
  }

  onMount(() => { load(); interval = setInterval(load, 60_000); });
  onDestroy(() => { clearInterval(interval); chart?.destroy(); });
</script>

<div class="page-header"><h1>Keyboard</h1></div>

{#if !data}
  <div class="loading">Loading…</div>
{:else}
  <div class="grid grid-4" style="margin-bottom:20px">
    <div class="card">
      <div class="card-title">Total Keys</div>
      <div class="stat-big accent">{fmtNum(data.total_keys)}</div>
    </div>
    <div class="card">
      <div class="card-title">Left Clicks</div>
      <div class="stat-big accent2">{fmtNum(data.total_left_clicks)}</div>
    </div>
    <div class="card">
      <div class="card-title">Right Clicks</div>
      <div class="stat-big accent3">{fmtNum(data.total_right_clicks)}</div>
    </div>
    <div class="card">
      <div class="card-title">Total Clicks</div>
      <div class="stat-big">{fmtNum((data.total_left_clicks ?? 0) + (data.total_right_clicks ?? 0))}</div>
    </div>
  </div>

  <div class="card">
    <div class="card-title">Daily Keys — last 30 days</div>
    <div class="chart-wrap-tall">
      <canvas bind:this={canvas}></canvas>
    </div>
  </div>
{/if}
