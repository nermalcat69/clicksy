<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { api } from '$lib/api';
  import { fmtF } from '$lib/utils';

  let data: any = null;
  let interval: ReturnType<typeof setInterval>;

  onMount(() => {
    const load = async () => { data = await api.typing(); };
    load();
    interval = setInterval(load, 15_000);
  });
  onDestroy(() => clearInterval(interval));
</script>

<div class="page-header"><h1>Typing</h1></div>

{#if !data}
  <div class="loading">Loading…</div>
{:else}
  <div class="grid grid-4">
    <div class="card">
      <div class="card-title">Avg Typing WPM</div>
      <div class="stat-big accent3">{fmtF(data.avg_typing_wpm)}</div>
      <div class="stat-sub">burst-only, today</div>
    </div>
    <div class="card">
      <div class="card-title">Peak 10s WPM</div>
      <div class="stat-big accent">{fmtF(data.peak_wpm_10s)}</div>
      <div class="stat-sub">this session</div>
    </div>
    <div class="card">
      <div class="card-title">Peak 1m WPM</div>
      <div class="stat-big accent2">{fmtF(data.peak_wpm_1m)}</div>
      <div class="stat-sub">today</div>
    </div>
    <div class="card">
      <div class="card-title">All-time Peak</div>
      <div class="stat-big">{fmtF(data.highest_wpm_ever)}</div>
      <div class="stat-sub">WPM ever</div>
    </div>
  </div>
{/if}
