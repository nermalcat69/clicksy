<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { api } from '$lib/api';
  import { fmtNum } from '$lib/utils';

  let data: any = null;
  let interval: ReturnType<typeof setInterval>;

  onMount(() => {
    const load = async () => { data = await api.mouse(); };
    load();
    interval = setInterval(load, 60_000);
  });
  onDestroy(() => clearInterval(interval));
</script>

<div class="page-header"><h1>Mouse &amp; Trackpad</h1></div>

{#if !data}
  <div class="loading">Loading…</div>
{:else}
  <div class="grid grid-4">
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
      <div class="stat-sub">today: {fmtNum(Math.round(data.today_scroll ?? 0))}</div>
    </div>
  </div>
{/if}
