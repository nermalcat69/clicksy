<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { Chart, registerables } from 'chart.js';
  import { api } from '$lib/api';
  import { fmtNum, fmtDuration, fmtF, fmtTime, CHART_DEFAULTS } from '$lib/utils';

  Chart.register(...registerables);

  let data: any = null;
  let history: any[] = [];
  let error = false;
  let canvas: HTMLCanvasElement;
  let chart: Chart | null = null;
  let interval: ReturnType<typeof setInterval>;

  async function load() {
    try {
      [data, history] = await Promise.all([api.stats(), api.historyDay()]);
      error = false;
      renderChart();
    } catch { error = true; }
  }

  function renderChart() {
    if (!canvas || !history.length) return;
    chart?.destroy();
    const labels = history.map(d => fmtTime(d.timestamp));
    chart = new Chart(canvas, {
      type: 'line',
      data: {
        labels,
        datasets: [
          {
            label: 'Keys / min',
            data: history.map(d => d.keys),
            borderColor: CHART_DEFAULTS.color.green,
            backgroundColor: 'rgba(74,222,128,0.08)',
            fill: true, tension: 0.3, pointRadius: 0, borderWidth: 1.5,
          },
          {
            label: 'Clicks / min',
            data: history.map(d => d.left_clicks + d.right_clicks),
            borderColor: CHART_DEFAULTS.color.blue,
            backgroundColor: 'transparent',
            fill: false, tension: 0.3, pointRadius: 0, borderWidth: 1.5,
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
          y: { grid: { color: CHART_DEFAULTS.grid }, ticks: { color: CHART_DEFAULTS.tick, font: { size: 10 } } },
        },
      },
    });
  }

  onMount(() => { load(); interval = setInterval(load, 30_000); });
  onDestroy(() => { clearInterval(interval); chart?.destroy(); });
</script>

<div class="page-header">
  <h1>Overview</h1>
  <p>Updated every 30s — all data is local, nothing leaves your Mac</p>
</div>

{#if error}
  <div class="offline">
    <div style="font-size:32px">⌨</div>
    <div>macstatsd is not running</div>
    <div class="code">macstats daemon start</div>
    <div style="font-size:11px;color:var(--muted)">Then grant Accessibility in System Settings → Privacy &amp; Security</div>
  </div>
{:else if !data}
  <div class="loading">Loading…</div>
{:else}
  <!-- Status row -->
  <div style="display:flex;align-items:center;gap:12px;margin-bottom:20px">
    <span class="pill" class:active={data.is_active} class:idle={!data.is_active}>
      {data.is_active ? '● Active' : '○ Idle'}
    </span>
    <span style="color:var(--muted);font-size:11px">
      Uptime: {fmtDuration(data.uptime_seconds)}
    </span>
    {#if data.current_wpm > 0}
      <span style="color:var(--accent);font-size:11px">{fmtF(data.current_wpm)} WPM</span>
    {/if}
  </div>

  <!-- Today -->
  <div class="section-title">Today</div>
  <div class="grid grid-4" style="margin-bottom:20px">
    <div class="card">
      <div class="card-title">Keys</div>
      <div class="stat-big accent">{fmtNum(data.today?.keys)}</div>
      <div class="stat-sub">Lifetime: {fmtNum(data.lifetime?.total_keys)}</div>
    </div>
    <div class="card">
      <div class="card-title">Clicks</div>
      <div class="stat-big accent2">{fmtNum((data.today?.left_clicks ?? 0) + (data.today?.right_clicks ?? 0))}</div>
      <div class="stat-sub">Lifetime: {fmtNum((data.lifetime?.total_left_clicks ?? 0) + (data.lifetime?.total_right_clicks ?? 0))}</div>
    </div>
    <div class="card">
      <div class="card-title">Active Time</div>
      <div class="stat-big">{fmtDuration(data.today?.active_seconds)}</div>
      <div class="stat-sub">Lifetime: {fmtDuration(data.lifetime?.total_active_seconds)}</div>
    </div>
    <div class="card">
      <div class="card-title">Avg WPM</div>
      <div class="stat-big accent3">{fmtF(data.today?.average_wpm)}</div>
      <div class="stat-sub">Peak ever: {fmtF(data.lifetime?.highest_wpm)}</div>
    </div>
  </div>

  <!-- Activity chart -->
  <div class="card" style="margin-bottom:20px">
    <div class="card-title">Activity — last 24 hours</div>
    <div class="chart-wrap">
      <canvas bind:this={canvas}></canvas>
    </div>
  </div>

  <!-- Bottom row: lifetime + battery + productivity -->
  <div class="grid grid-3">
    <div class="card">
      <div class="card-title">Lifetime Stats</div>
      <div class="kv-list">
        <div class="kv"><span class="k">Sessions</span>     <span class="v">{fmtNum(data.lifetime?.total_sessions)}</span></div>
        <div class="kv"><span class="k">Reboots</span>      <span class="v">{fmtNum(data.lifetime?.total_reboots)}</span></div>
        <div class="kv"><span class="k">Sleeps</span>       <span class="v">{fmtNum(data.lifetime?.total_sleeps)}</span></div>
        <div class="kv"><span class="k">Total scroll</span> <span class="v">{fmtNum(Math.round(data.lifetime?.total_scroll ?? 0))}</span></div>
      </div>
    </div>

    {#if data.battery}
      <div class="card">
        <div class="card-title">Battery</div>
        <div class="stat-big" style="font-size:22px">{fmtF(data.battery.charge_percent)}%
          {#if data.battery.is_charging}<span class="pill charging" style="font-size:10px;margin-left:8px">charging</span>{/if}
        </div>
        <div class="bat-bar-outer">
          <div class="bat-bar-inner" style="width:{data.battery.charge_percent ?? 0}%;background:{data.battery.charge_percent > 20 ? 'var(--accent)' : 'var(--danger)'}"></div>
        </div>
        <div class="kv-list" style="margin-top:12px">
          <div class="kv"><span class="k">Health</span>       <span class="v">{fmtF(data.battery.health_percent)}%</span></div>
          <div class="kv"><span class="k">Cycle count</span> <span class="v">{fmtNum(data.battery.cycle_count)}</span></div>
        </div>
      </div>
    {:else}
      <div class="card"><div class="card-title">Battery</div><div style="color:var(--muted);font-size:11px;margin-top:8px">Sampling soon…</div></div>
    {/if}

    <div class="card">
      <div class="card-title">Productivity Score</div>
      <div class="stat-big accent">{Math.round(data.productivity?.daily ?? 0)}<span style="font-size:16px;color:var(--muted)">/100</span></div>
      <div class="stat-sub">today</div>
      <div class="spacer"></div>
      <div class="kv-list">
        <div class="kv"><span class="k">Lifetime avg</span> <span class="v">{Math.round(data.productivity?.lifetime ?? 0)}</span></div>
      </div>
    </div>
  </div>
{/if}
