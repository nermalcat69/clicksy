<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { api } from '$lib/api';
  import { fmtNum } from '$lib/utils';

  let data: any = null;
  let interval: ReturnType<typeof setInterval>;

  onMount(() => {
    const load = async () => { data = await api.keyboard(); };
    load();
    interval = setInterval(load, 60_000);
  });
  onDestroy(() => clearInterval(interval));
</script>

<div class="page-header"><h1>Keyboard</h1></div>

{#if !data}
  <div class="loading">Loading…</div>
{:else}
  <div class="grid grid-2">
    <div class="card">
      <div class="card-title">Total Keys (lifetime)</div>
      <div class="stat-big accent">{fmtNum(data.total_keys)}</div>
    </div>
    <div class="card">
      <div class="card-title">Keys Today</div>
      <div class="stat-big accent3">{fmtNum(data.today_keys)}</div>
    </div>
  </div>
{/if}
