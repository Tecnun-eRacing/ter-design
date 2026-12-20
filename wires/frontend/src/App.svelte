<script lang="ts">
  import { onMount } from 'svelte';
  import { api, onUnauthorized } from './lib/api';
  import { session } from './lib/session.svelte';
  import Login from './components/Login.svelte';
  import HarnessList from './components/HarnessList.svelte';
  import Editor from './components/Editor.svelte';
  import Toasts from './components/Toasts.svelte';

  type Route = { name: 'list' } | { name: 'editor'; id: string };

  function parseHash(): Route {
    const h = location.hash.replace(/^#/, '');
    const m = h.match(/^\/h\/([^/?#]+)/);
    if (m) return { name: 'editor', id: decodeURIComponent(m[1]) };
    return { name: 'list' };
  }

  let route = $state<Route>(parseHash());

  onMount(() => {
    onUnauthorized(() => {
      session.role = null;
    });
    const onHash = () => (route = parseHash());
    window.addEventListener('hashchange', onHash);
    api
      .me()
      .then((r) => (session.role = r.role))
      .catch(() => (session.role = null))
      .finally(() => (session.checked = true));
    return () => window.removeEventListener('hashchange', onHash);
  });
</script>

{#if !session.checked}
  <div class="splash">Loading…</div>
{:else if !session.role}
  <Login />
{:else if route.name === 'editor'}
  {#key route.id}
    <Editor harnessId={route.id} />
  {/key}
{:else}
  <HarnessList />
{/if}

<Toasts />

<style>
  .splash {
    display: grid;
    place-items: center;
    height: 100vh;
    color: var(--muted);
  }
</style>
