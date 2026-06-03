<script lang="ts">
  import '../app.css';
  import { page } from '$app/stores';
  import { onMount, onDestroy } from 'svelte';
  import { api } from '$lib/api';

  let isActive = false;
  let daemonOk = false;
  let interval: ReturnType<typeof setInterval>;
  let theme: 'dark' | 'light' = 'dark';

  function toggleTheme() {
    theme = theme === 'dark' ? 'light' : 'dark';
    document.documentElement.setAttribute('data-theme', theme);
    localStorage.setItem('macstats-theme', theme);
  }

  async function ping() {
    try {
      const s = await api.stats();
      daemonOk = true;
      isActive  = s.is_active;
    } catch {
      daemonOk = false;
    }
  }

  onMount(() => {
    const saved = localStorage.getItem('macstats-theme') as 'dark' | 'light' | null;
    if (saved) {
      theme = saved;
      document.documentElement.setAttribute('data-theme', theme);
    }
    ping();
    interval = setInterval(ping, 10_000);
  });
  onDestroy(() => clearInterval(interval));

  const links = [
    { href: '/',            label: 'Overview',    icon: '◈' },
    { href: '/keyboard',    label: 'Keyboard',     icon: '⌨' },
    { href: '/typing',      label: 'Typing',       icon: '⚡' },
    { href: '/mouse',       label: 'Mouse',        icon: '⊙' },
    { href: '/battery',     label: 'Battery',      icon: '▮' },
    { href: '/sessions',    label: 'Sessions',     icon: '≋' },
    { href: '/achievements',label: 'Achievements', icon: '★' },
  ];
</script>

<div class="app">
  <aside class="sidebar">
    <div class="brand">Mac<span>Stats</span></div>

    <nav>
      {#each links as { href, label, icon }}
        <a {href} class:active={$page.url.pathname === href}>
          <span class="icon">{icon}</span>{label}
        </a>
      {/each}
    </nav>

    <button class="theme-toggle" on:click={toggleTheme}>
      {theme === 'dark' ? '☀ Light mode' : '◑ Dark mode'}
    </button>

    <div class="daemon-status">
      <div class="dot" class:active={daemonOk && isActive}></div>
      {#if !daemonOk}
        daemon offline
      {:else if isActive}
        active
      {:else}
        idle
      {/if}
    </div>
  </aside>

  <main class="main">
    <slot />
  </main>
</div>
