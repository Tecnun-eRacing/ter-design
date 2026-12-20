<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api';
  import { session } from '../lib/session.svelte';
  import { ed } from '../lib/store.svelte';
  import Canvas from './Canvas.svelte';
  import Sidebar from './Sidebar.svelte';
  import Inspector from './Inspector.svelte';
  import WarningsPanel from './WarningsPanel.svelte';
  import WireTable from './WireTable.svelte';

  let { harnessId }: { harnessId: string } = $props();

  let loaded = $state(false);

  onMount(() => {
    ed.reset(harnessId);
    ed.reload()
      .catch(() => {})
      .finally(() => (loaded = true));
    const t = setInterval(() => ed.poll(), 5000);
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
      if (e.key === 'Escape') {
        ed.selection = null;
        ed.draft = null;
      } else if (e.key === 'f') {
        ed.fit();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => {
      clearInterval(t);
      window.removeEventListener('keydown', onKey);
    };
  });

  async function logout() {
    try {
      await api.logout();
    } catch {
      /* ignore */
    }
    session.role = null;
  }

  const issueSeverity = $derived(ed.errorCount ? 'error' : ed.warningCount ? 'warning' : 'ok');
</script>

<div class={['editor', { 'no-warnings': !ed.showWarnings }]}>
  <header class="toolbar">
    <a class="back" href="#/" title="All harnesses">← Harnesses</a>
    <div class="title">
      <span class="name">{ed.full?.harness.name ?? '…'}</span>
      {#if ed.full}<span class="rev faint">rev {ed.full.harness.revision}</span>{/if}
    </div>

    <div class="tabs">
      <button class={{ on: ed.tab === 'canvas' }} onclick={() => (ed.tab = 'canvas')}>Canvas</button>
      <button class={{ on: ed.tab === 'table' }} onclick={() => (ed.tab = 'table')}>
        Wire list <span class="count">{ed.wires.length}</span>
      </button>
    </div>

    <div class="spacer"></div>

    {#if ed.tab === 'canvas'}
      <div class="group">
        <button class="small" title="Zoom out" onclick={() => ed.zoomAt(ed.canvasW / 2, ed.canvasH / 2, 1 / 1.25)}>−</button>
        <span class="zoom mono">{Math.round(ed.view.k * 100)}%</span>
        <button class="small" title="Zoom in" onclick={() => ed.zoomAt(ed.canvasW / 2, ed.canvasH / 2, 1.25)}>+</button>
        <button class="small" title="Fit to view (F)" onclick={() => ed.fit()}>Fit</button>
      </div>
      <div class="group">
        <button class={['small', { on: ed.showLabels }]} onclick={() => (ed.showLabels = !ed.showLabels)} title="Always show wire labels">Labels</button>
        <button class={['small', { on: ed.showIssues }]} onclick={() => (ed.showIssues = !ed.showIssues)} title="Highlight wires and pins with issues">Show issues</button>
      </div>
    {/if}

    <button class={[`issues ${issueSeverity}`, { on: ed.showWarnings }]} onclick={() => (ed.showWarnings = !ed.showWarnings)} title="Toggle warnings panel">
      {#if ed.errorCount}<span class="badge error">{ed.errorCount}</span>{/if}
      <span class={['badge warning', { zero: !ed.warningCount }]}>{ed.warningCount}</span>
      Issues
    </button>

    <a class="btn small" href={api.exportUrl(harnessId)} download title="Download JSON export">Export</a>
    <span class="role {session.role}">{session.role === 'edit' ? 'editor' : 'read-only'}</span>
    <button class="ghost small" onclick={logout}>Log out</button>
  </header>

  <aside class="sidebar"><Sidebar /></aside>

  <section class="main">
    {#if !ed.full}
      <div class="placeholder">
        {#if ed.loadError}<span class="err">Could not load harness: {ed.loadError}</span>{:else if loaded}…{:else}Loading…{/if}
      </div>
    {:else if ed.tab === 'canvas'}
      <Canvas />
    {:else}
      <WireTable />
    {/if}
  </section>

  <aside class="inspector"><Inspector /></aside>

  {#if ed.showWarnings}
    <section class="warnings"><WarningsPanel /></section>
  {/if}
</div>

<style>
  .editor {
    height: 100vh;
    display: grid;
    grid-template-columns: 260px 1fr 310px;
    grid-template-rows: 44px 1fr 190px;
    grid-template-areas:
      'tb tb tb'
      'sb main insp'
      'sb warn insp';
    overflow: hidden;
  }
  .editor.no-warnings {
    grid-template-rows: 44px 1fr 0;
  }
  .toolbar {
    grid-area: tb;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 12px;
    background: var(--panel);
    border-bottom: 1px solid var(--border);
    min-width: 0;
  }
  .back {
    color: var(--muted);
    white-space: nowrap;
  }
  .back:hover {
    color: var(--text);
    text-decoration: none;
  }
  .title {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
    padding-left: 10px;
    border-left: 1px solid var(--border);
  }
  .name {
    font-weight: 600;
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 260px;
  }
  .rev {
    font-size: 11px;
  }
  .tabs {
    display: flex;
    gap: 2px;
    margin-left: 12px;
    background: var(--bg-2);
    border: 1px solid var(--border);
    border-radius: 7px;
    padding: 2px;
  }
  .tabs button {
    border: none;
    background: transparent;
    padding: 4px 10px;
  }
  .tabs button.on {
    background: var(--panel-2);
    color: var(--text);
    box-shadow: 0 1px 2px #0006;
  }
  .count {
    font-size: 11px;
    color: var(--muted);
  }
  .spacer {
    flex: 1;
  }
  .group {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .zoom {
    width: 44px;
    text-align: center;
    font-size: 11px;
    color: var(--muted);
  }
  .issues {
    gap: 5px;
  }
  .badge {
    min-width: 18px;
    padding: 0 5px;
    height: 17px;
    border-radius: 9px;
    font-size: 11px;
    font-weight: 700;
    display: inline-grid;
    place-items: center;
    color: #111;
  }
  .badge.warning {
    background: var(--warn);
  }
  .badge.error {
    background: var(--err);
    color: #fff;
  }
  .badge.zero {
    background: #2f6b4c;
    color: #bfeed6;
  }
  .role {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 10px;
    border: 1px solid var(--border-2);
    color: var(--muted);
    white-space: nowrap;
  }
  .role.edit {
    color: #9fe0bf;
    border-color: #2f6b4c;
  }
  .sidebar {
    grid-area: sb;
    border-right: 1px solid var(--border);
    background: var(--panel);
    overflow: hidden;
    min-height: 0;
  }
  .main {
    grid-area: main;
    position: relative;
    overflow: hidden;
    min-width: 0;
    min-height: 0;
  }
  .inspector {
    grid-area: insp;
    border-left: 1px solid var(--border);
    background: var(--panel);
    overflow: auto;
    min-height: 0;
  }
  .warnings {
    grid-area: warn;
    border-top: 1px solid var(--border);
    background: var(--panel);
    overflow: hidden;
    min-height: 0;
  }
  .placeholder {
    height: 100%;
    display: grid;
    place-items: center;
    color: var(--muted);
  }
  .err {
    color: var(--err);
  }
</style>
