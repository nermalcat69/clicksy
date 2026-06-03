<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { api } from '$lib/api';
  import { fmtNum, fmtDuration, fmtF } from '$lib/utils';

  let data: any = null;
  let error = false;
  let interval: ReturnType<typeof setInterval>;

  async function load() {
    try {
      data  = await api.stats();
      error = false;
    } catch { error = true; }
  }

  onMount(() => { load(); interval = setInterval(load, 30_000); });
  onDestroy(() => clearInterval(interval));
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
    <div style="font-size:11px;color:var(--muted)">Then grant Accessibility + Input Monitoring in System Settings</div>
  </div>
{:else if !data}
  <div class="loading">Loading…</div>
{:else}
  <div style="display:flex;align-items:center;gap:12px;margin-bottom:20px">
    <span class="pill" class:active={data.is_active} class:idle={!data.is_active}>
      {data.is_active ? '● Active' : '○ Idle'}
    </span>
    <span style="color:var(--muted);font-size:11px">Uptime: {fmtDuration(data.uptime_seconds)}</span>
  </div>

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
      <div class="card-title">Avg Typing WPM</div>
      <div class="stat-big accent3">{fmtF(data.today?.average_wpm)}</div>
      <div class="stat-sub">Peak ever: {fmtF(data.lifetime?.highest_wpm)}</div>
    </div>
  </div>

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
        <div class="stat-big" style="font-size:22px">{fmtF(data.battery.charge_percent)}%</div>
        <div class="bat-bar-outer">
          <div class="bat-bar-inner" style="width:{data.battery.charge_percent ?? 0}%;background:{data.battery.charge_percent > 20 ? 'var(--accent)' : 'var(--danger)'}"></div>
        </div>
        <div class="kv-list" style="margin-top:12px">
          <div class="kv"><span class="k">Health</span>      <span class="v">{fmtF(data.battery.health_percent)}%</span></div>
          <div class="kv"><span class="k">Cycles</span>      <span class="v">{fmtNum(data.battery.cycle_count)}</span></div>
          <div class="kv"><span class="k">Plugged in</span>  <span class="v">{data.battery.is_charging ? 'Yes' : 'No'}</span></div>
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
