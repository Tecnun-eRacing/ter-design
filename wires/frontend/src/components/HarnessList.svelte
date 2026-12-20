<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api';
  import { session, toast, toastError } from '../lib/session.svelte';
  import type { Harness } from '../lib/types';

  let harnesses = $state<Harness[]>([]);
  let loading = $state(true);
  let newName = $state('');
  let newDesc = $state('');
  let renaming = $state<string | null>(null);
  let renameName = $state('');
  let renameDesc = $state('');
  let filter = $state('');
  let fileInput = $state<HTMLInputElement | null>(null);

  const editable = $derived(session.role === 'edit');
  const shown = $derived(
    harnesses
      .filter((h) => !filter || (h.name + ' ' + h.description).toLowerCase().includes(filter.toLowerCase()))
      .sort((a, b) => b.updated_at.localeCompare(a.updated_at)),
  );

  async function load() {
    try {
      harnesses = await api.listHarnesses();
    } catch (e) {
      toastError(e);
    } finally {
      loading = false;
    }
  }

  onMount(load);

  async function create(e: SubmitEvent) {
    e.preventDefault();
    if (!newName.trim()) return;
    try {
      const h = await api.createHarness({ name: newName.trim(), description: newDesc.trim() });
      newName = '';
      newDesc = '';
      location.hash = `#/h/${h.id}`;
    } catch (err) {
      toastError(err);
    }
  }

  function startRename(h: Harness) {
    renaming = h.id;
    renameName = h.name;
    renameDesc = h.description;
  }

  async function saveRename(h: Harness) {
    try {
      await api.patchHarness(h.id, { name: renameName.trim() || h.name, description: renameDesc });
      renaming = null;
      await load();
    } catch (e) {
      toastError(e);
    }
  }

  async function duplicate(h: Harness) {
    try {
      await api.duplicateHarness(h.id);
      toast(`Duplicated “${h.name}”`);
      await load();
    } catch (e) {
      toastError(e);
    }
  }

  async function remove(h: Harness) {
    if (!confirm(`Delete harness “${h.name}” and all its nodes and wires? This cannot be undone.`)) return;
    try {
      await api.deleteHarness(h.id);
      await load();
    } catch (e) {
      toastError(e);
    }
  }

  async function onImport(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    try {
      const data = JSON.parse(await file.text());
      const h = await api.importHarness(data);
      toast(`Imported “${h?.name ?? file.name}”`);
      await load();
    } catch (err) {
      toastError(err instanceof SyntaxError ? new Error('Not a valid JSON file') : err);
    }
  }

  async function logout() {
    try {
      await api.logout();
    } catch {
      /* ignore */
    }
    session.role = null;
  }

  function fmtDate(s: string) {
    const d = new Date(s);
    return isNaN(d.getTime()) ? s : d.toLocaleString();
  }
</script>

<div class="page">
  <header>
    <div class="brand">
      <svg viewBox="0 0 48 32" width="30" height="20" aria-hidden="true">
        <path d="M6 24 C20 24 28 8 42 8" stroke="#e5a33d" stroke-width="4" fill="none" stroke-linecap="round" />
        <path d="M6 8 C20 8 28 24 42 24" stroke="#3e7bfa" stroke-width="4" fill="none" stroke-linecap="round" />
      </svg>
      <h1>Harnesses</h1>
    </div>
    <div class="right">
      <span class="role {session.role}">{session.role === 'edit' ? 'editor' : 'read-only'}</span>
      <button class="ghost" onclick={logout}>Log out</button>
    </div>
  </header>

  <main>
    <div class="bar">
      <input class="search" placeholder="Filter harnesses…" bind:value={filter} />
      {#if editable}
        <button onclick={() => fileInput?.click()} title="Import a harness from an exported JSON file">Import JSON…</button>
        <input type="file" accept=".json,application/json" bind:this={fileInput} onchange={onImport} hidden />
      {/if}
    </div>

    {#if editable}
      <form class="create" onsubmit={create}>
        <input placeholder="New harness name (e.g. LV harness)" bind:value={newName} />
        <input placeholder="Description (optional)" bind:value={newDesc} />
        <button class="primary" type="submit" disabled={!newName.trim()}>Create</button>
      </form>
    {/if}

    {#if loading}
      <p class="muted">Loading…</p>
    {:else if !shown.length}
      <div class="empty">
        {#if harnesses.length}No harness matches the filter.{:else}No harnesses yet.{#if editable} Create one above.{/if}{/if}
      </div>
    {:else}
      <div class="list">
        {#each shown as h (h.id)}
          <div class="row">
            {#if renaming === h.id}
              <form class="rename" onsubmit={(e) => { e.preventDefault(); saveRename(h); }}>
                <!-- svelte-ignore a11y_autofocus -->
                <input bind:value={renameName} autofocus />
                <input bind:value={renameDesc} placeholder="Description" />
                <button class="primary small" type="submit">Save</button>
                <button class="small" type="button" onclick={() => (renaming = null)}>Cancel</button>
              </form>
            {:else}
              <a class="main" href={`#/h/${h.id}`}>
                <div class="name">{h.name}</div>
                {#if h.description}<div class="desc muted">{h.description}</div>{/if}
              </a>
              <div class="meta faint">
                <span>rev {h.revision}</span>
                <span>{fmtDate(h.updated_at)}</span>
              </div>
              <div class="actions">
                <a class="btn small" href={api.exportUrl(h.id)} download title="Download JSON export">Export</a>
                {#if editable}
                  <button class="small" onclick={() => startRename(h)}>Rename</button>
                  <button class="small" onclick={() => duplicate(h)}>Duplicate</button>
                  <button class="small danger" onclick={() => remove(h)}>Delete</button>
                {/if}
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  </main>
</div>

<style>
  .page {
    height: 100%;
    overflow: auto;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 24px;
    border-bottom: 1px solid var(--border);
    background: var(--panel);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  h1 {
    font-size: 16px;
    margin: 0;
  }
  .right {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .role {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 10px;
    border: 1px solid var(--border-2);
    color: var(--muted);
  }
  .role.edit {
    color: #9fe0bf;
    border-color: #2f6b4c;
  }
  main {
    max-width: 960px;
    margin: 0 auto;
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .bar {
    display: flex;
    gap: 8px;
  }
  .create {
    display: grid;
    grid-template-columns: 1fr 1.4fr auto;
    gap: 8px;
    padding: 12px;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .list {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--border);
    border-radius: 8px;
    overflow: hidden;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 10px 14px;
    background: var(--panel);
    border-bottom: 1px solid var(--border);
  }
  .row:last-child {
    border-bottom: none;
  }
  .row:hover {
    background: #1b212a;
  }
  .main {
    flex: 1;
    min-width: 0;
    color: var(--text);
  }
  .main:hover {
    text-decoration: none;
  }
  .main:hover .name {
    color: var(--accent);
  }
  .name {
    font-weight: 600;
    font-size: 14px;
  }
  .desc {
    font-size: 12px;
    margin-top: 2px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    font-size: 11px;
  }
  .actions {
    display: flex;
    gap: 6px;
  }
  .rename {
    display: grid;
    grid-template-columns: 1fr 1.4fr auto auto;
    gap: 8px;
    width: 100%;
  }
  .empty {
    padding: 40px;
    text-align: center;
    color: var(--muted);
    border: 1px dashed var(--border-2);
    border-radius: 8px;
  }
</style>
