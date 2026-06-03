<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { api } from '$lib/api';
  import { fmtTs } from '$lib/utils';

  const ICONS: Record<string, string> = {
    'First Keys':         '⌨',
    'Typist':             '📝',
    'Power Typist':       '⚡',
    'Million Keys':       '🏆',
    'Ten Million Keys':   '🌟',
    'Centurion Clicks':   '🖱',
    'Click Master':       '🎯',
    'Click Legend':       '💎',
    'First Week':         '📅',
    'Century':            '🗓',
    'Year One':           '🎉',
    'Speed Demon':        '🔥',
    'Marathon Session':   '⏱',
  };

  let data: any = null;
  let unlocked = 0;
  let interval: ReturnType<typeof setInterval>;

  onMount(() => {
    const load = async () => {
      data = await api.achievements();
      unlocked = data?.achievements?.filter((a: any) => a.unlocked_at != null).length ?? 0;
    };
    load();
    interval = setInterval(load, 60_000);
  });
  onDestroy(() => clearInterval(interval));
</script>

<div class="page-header">
  <h1>Achievements</h1>
  {#if data}<p>{unlocked} / {data.achievements?.length ?? 0} unlocked</p>{/if}
</div>

{#if !data}
  <div class="loading">Loading…</div>
{:else}
  <!-- Unlocked first -->
  {@const sorted = [...(data.achievements ?? [])].sort((a, b) =>
    (b.unlocked_at ?? 0) - (a.unlocked_at ?? 0) || a.name.localeCompare(b.name)
  )}
  <div class="ach-grid">
    {#each sorted as a}
      <div class="ach-card" class:unlocked={a.unlocked_at != null}>
        <div class="ach-icon">{ICONS[a.name] ?? '●'}</div>
        <div>
          <div class="ach-name">{a.name}</div>
          <div class="ach-desc">{a.description}</div>
          {#if a.unlocked_at}
            <div class="ach-date">{fmtTs(a.unlocked_at)}</div>
          {/if}
        </div>
      </div>
    {/each}
  </div>
{/if}
