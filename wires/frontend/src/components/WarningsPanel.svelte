<script lang="ts">
  import { ed } from '../lib/store.svelte';
  import type { IssueKind, Severity } from '../lib/types';

  let filter = $state<'all' | Severity>('all');
  let hideUnconnected = $state(false);

  const KIND_LABEL: Record<IssueKind, string> = {
    multiple_wires_on_pin: 'Multiple wires',
    unconnected_pin: 'Unconnected',
    self_wire: 'Self wire',
    duplicate_wire: 'Duplicate',
    same_connector_wire: 'Same connector',
    through_pin_one_side: 'Pass-through one side',
  };

  const list = $derived(
    ed.issues
      .map((issue, idx) => ({ issue, idx }))
      .filter(({ issue }) => (filter === 'all' || issue.severity === filter) && !(hideUnconnected && issue.kind === 'unconnected_pin'))
      .sort((a, b) => (a.issue.severity === b.issue.severity ? a.idx - b.idx : a.issue.severity === 'error' ? -1 : 1)),
  );
  const unconnected = $derived(ed.issues.filter((i) => i.kind === 'unconnected_pin').length);
</script>

<div class="panel">
  <div class="head">
    <span class="title">Issues</span>
    <div class="filters">
      <button class={['small', { on: filter === 'all' }]} onclick={() => (filter = 'all')}>All {ed.issues.length}</button>
      <button class={['small', { on: filter === 'error' }]} onclick={() => (filter = 'error')}><span class="dot error"></span>{ed.errorCount}</button>
      <button class={['small', { on: filter === 'warning' }]} onclick={() => (filter = 'warning')}><span class="dot warning"></span>{ed.warningCount}</button>
      {#if unconnected}
        <label class="chk"><input type="checkbox" bind:checked={hideUnconnected} /> hide unconnected ({unconnected})</label>
      {/if}
    </div>
    <button class="ghost small close" onclick={() => (ed.showWarnings = false)} title="Close">✕</button>
  </div>
  <div class="list">
    {#each list as { issue, idx } (idx)}
      <button class="item {issue.severity}" onclick={() => ed.focusIssue(issue)}>
        <span class="icon {issue.severity}">{issue.severity === 'error' ? '✕' : '!'}</span>
        <span class="kind">{KIND_LABEL[issue.kind] ?? issue.kind}</span>
        <span class="msg">{issue.message}</span>
      </button>
    {:else}
      <div class="ok">{ed.issues.length ? 'No issues match the filter.' : '✓ No issues — every pin is wired and nothing is double-connected.'}</div>
    {/each}
  </div>
</div>

<style>
  .panel {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 10px;
    border-bottom: 1px solid var(--border);
  }
  .title {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--muted);
  }
  .filters {
    display: flex;
    gap: 4px;
    align-items: center;
    flex: 1;
  }
  .chk {
    display: flex;
    gap: 5px;
    align-items: center;
    font-size: 12px;
    color: var(--muted);
    margin-left: 8px;
    cursor: pointer;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    display: inline-block;
  }
  .dot.warning {
    background: var(--warn);
  }
  .dot.error {
    background: var(--err);
  }
  .list {
    flex: 1;
    overflow-y: auto;
    padding: 4px;
  }
  .item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    background: none;
    border: 1px solid transparent;
    padding: 4px 8px;
    text-align: left;
    white-space: normal;
  }
  .item:hover:not(:disabled) {
    background: var(--panel-2);
    border-color: var(--border);
  }
  .icon {
    flex: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font-size: 10px;
    font-weight: 800;
    color: #111;
    background: var(--warn);
  }
  .icon.error {
    background: var(--err);
    color: #fff;
  }
  .kind {
    flex: none;
    width: 110px;
    font-size: 11px;
    color: var(--muted);
  }
  .msg {
    flex: 1;
  }
  .ok {
    padding: 12px;
    color: var(--ok);
  }
</style>
