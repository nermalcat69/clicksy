<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { api } from '$lib/api';
  import { fmtNum, fmtDuration, fmtTs } from '$lib/utils';

  let data: any = null;
  let interval: ReturnType<typeof setInterval>;

  onMount(() => {
    const load = async () => { data = await api.sessions(); };
    load();
    interval = setInterval(load, 30_000);
  });
  onDestroy(() => clearInterval(interval));
</script>

<div class="page-header"><h1>Sessions</h1></div>

{#if !data}
  <div class="loading">Loading…</div>
{:else}
  <div class="grid grid-3" style="margin-bottom:20px">
    <div class="card">
      <div class="card-title">Total Sessions</div>
      <div class="stat-big accent">{fmtNum(data.total_sessions)}</div>
    </div>
    <div class="card">
      <div class="card-title">Showing</div>
      <div class="stat-big">{data.sessions?.length ?? 0}</div>
      <div class="stat-sub">most recent</div>
    </div>
    <div class="card">
      <div class="card-title">Idle threshold</div>
      <div class="stat-big">5 min</div>
      <div class="stat-sub">session ends after 5 min idle</div>
    </div>
  </div>

  <div class="card">
    <div class="card-title">Recent Sessions</div>
    {#if !data.sessions?.length}
      <div style="color:var(--muted);font-size:11px;padding:16px 0">No sessions recorded yet</div>
    {:else}
      <table class="table" style="margin-top:12px">
        <thead>
          <tr>
            <th>Start</th>
            <th>End</th>
            <th>Duration</th>
            <th style="text-align:right">Keys</th>
            <th style="text-align:right">Clicks</th>
          </tr>
        </thead>
        <tbody>
          {#each data.sessions as s}
            <tr>
              <td>{fmtTs(s.start_time)}</td>
              <td>{s.end_time ? fmtTs(s.end_time) : '<span style="color:var(--accent)">active</span>'}</td>
              <td>{s.end_time ? fmtDuration(s.end_time - s.start_time) : '—'}</td>
              <td style="text-align:right">{fmtNum(s.keys)}</td>
              <td style="text-align:right">{fmtNum((s.left_clicks ?? 0) + (s.right_clicks ?? 0))}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
{/if}
