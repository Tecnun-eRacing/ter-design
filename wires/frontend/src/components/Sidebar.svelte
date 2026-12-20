<script lang="ts">
  import { api } from '../lib/api';
  import { swatchBackground } from '../lib/colors';
  import { snap } from '../lib/geometry';
  import { session } from '../lib/session.svelte';
  import { ed } from '../lib/store.svelte';
  import { copyText } from '../lib/clipboard';
  import { AI_PROMPT } from '../lib/nodeJson';
  import { toast } from '../lib/session.svelte';
  import ImportNodeDialog from './ImportNodeDialog.svelte';

  let dialog = $state<'import' | 'prompt' | null>(null);

  async function copyPrompt() {
    if (await copyText(AI_PROMPT)) toast('AI prompt copied: paste it into an AI chat together with a picture of the connector');
    else dialog = 'prompt';
  }

  const editable = $derived(session.role === 'edit');
  const realNodes = $derived(
    ed.nodes.filter((n) => !n.is_open).sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true })),
  );
  const listed = $derived(ed.searchMatch.active ? realNodes.filter((n) => ed.searchMatch.nodes.has(n.id)) : realNodes);
  const allVisible = $derived(realNodes.every((n) => !ed.hidden.has(n.id)));
  const wireMatches = $derived(ed.searchMatch.active ? ed.wires.filter((w) => ed.searchMatch.wires.has(w.id)) : []);

  async function addNode() {
    const id = ed.harnessId;
    if (!id) return;
    const c = ed.viewCenter();
    const names = new Set(ed.nodes.map((n) => n.name));
    let i = realNodes.length + 1;
    while (names.has(`Node ${i}`)) i++;
    const n = await ed.act(() => api.createNode(id, { name: `Node ${i}`, x: snap(c.x - 110), y: snap(c.y - 40) }));
    if (n && n.id) ed.selectOnly({ kind: 'node', id: n.id });
  }

  function toggleAll() {
    if (allVisible) for (const n of realNodes) ed.hidden.add(n.id);
    else ed.hidden.clear();
  }

  function toggleHidden(id: string) {
    if (ed.hidden.has(id)) ed.hidden.delete(id);
    else ed.hidden.add(id);
  }

  function toggleCollapsed(id: string) {
    if (ed.collapsed.has(id)) ed.collapsed.delete(id);
    else ed.collapsed.add(id);
  }

  function toggleColor(key: string) {
    if (ed.disabledColors.has(key)) ed.disabledColors.delete(key);
    else ed.disabledColors.add(key);
  }

  function focus(id: string) {
    ed.focusNode = ed.focusNode === id ? null : id;
    if (ed.focusNode) {
      ed.hidden.delete(id);
      queueMicrotask(() => ed.fit());
    }
  }

  function nodeIssueCount(id: string) {
    let n = 0;
    for (const i of ed.issues) if (i.pin_ids.some((p) => ed.pinIndex.get(p)?.node.id === id)) n++;
    return n;
  }
</script>

<div class="sidebar">
  <div class="search">
    <input type="search" placeholder="Search nodes, connectors, pins, wires…" bind:value={ed.search} />
  </div>

  {#if editable}
    <div class="pad">
      <button class="primary add" onclick={addNode}>+ Add node</button>
      <div class="add-row">
        <button class="small" onclick={() => (dialog = 'import')} title="Create nodes from pasted JSON">Import node</button>
        <button class="small" onclick={copyPrompt} title="Copy instructions for an AI to turn a connector picture into node JSON">Copy AI prompt</button>
      </div>
    </div>
  {/if}

  {#if dialog}
    <ImportNodeDialog mode={dialog} onclose={() => (dialog = null)} />
  {/if}

  <div class="section">
    <div class="sec-title">
      <span>Nodes <span class="faint">{realNodes.length}</span></span>
      {#if realNodes.length}
        <button class="ghost small" onclick={toggleAll}>{allVisible ? 'Hide all' : 'Show all'}</button>
      {/if}
    </div>
    {#if ed.focusNode}
      <div class="focus-bar">
        <span>Focus: <b>{ed.nodeById.get(ed.focusNode)?.name ?? '?'}</b> + neighbours</span>
        <button class="small" onclick={() => (ed.focusNode = null)}>Clear</button>
      </div>
    {/if}
    <div class="nodes">
      {#each listed as n (n.id)}
        {const issues = $derived(nodeIssueCount(n.id))}
        <div
          class={['node-row', { sel: ed.selectedNodeIds.has(n.id), dim: !ed.visibleNodeIds.has(n.id), focused: ed.focusNode === n.id }]}
        >
          <input type="checkbox" checked={!ed.hidden.has(n.id)} onchange={() => toggleHidden(n.id)} title="Show / hide" />
          <span class="ncolor" style:background={n.color || '#2a3242'}></span>
          <button
            class="nname"
            onclick={(e) => {
              if (e.ctrlKey || e.metaKey || e.shiftKey) {
                ed.toggleNodeSelected(n.id);
                return;
              }
              ed.selectOnly({ kind: 'node', id: n.id });
              ed.tab = 'canvas';
              ed.focusNodeOnCanvas(n.id);
            }}
            title={n.description || n.name}
          >
            {n.name}
          </button>
          {#if issues && ed.showIssues}<span class="ni" title="{issues} issue(s)">{issues}</span>{/if}
          <button
            class={['icon', { on: ed.isCollapsed(n) }]}
            onclick={() => toggleCollapsed(n.id)}
            title="Collapse this node"
            disabled={ed.collapseAll}>▭</button
          >
          <button class={['icon', { on: ed.focusNode === n.id }]} onclick={() => focus(n.id)} title="Focus: show only this node and its direct neighbours"
            >◎</button
          >
        </div>
      {:else}
        <div class="faint empty">{ed.searchMatch.active ? 'No match' : 'No nodes yet'}</div>
      {/each}
    </div>
  </div>

  {#if wireMatches.length}
    <div class="section">
      <div class="sec-title"><span>Matching wires <span class="faint">{wireMatches.length}</span></span></div>
      <div class="nodes">
        {#each wireMatches.slice(0, 50) as w (w.id)}
          <button class="wire-row" onclick={() => ed.focusWire(w.id)}>
            <span class="swatch" style:background={swatchBackground(w.color)}></span>
            <span class="wl">{w.label || '(no label)'}</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}

  <div class="section">
    <div class="sec-title"><span>View</span></div>
    <label class="toggle"><input type="checkbox" bind:checked={ed.hideOpen} /> Hide OPEN node</label>
    <label class="toggle"><input type="checkbox" bind:checked={ed.onlyIssues} /> Only wires with issues</label>
    <label class="toggle"><input type="checkbox" bind:checked={ed.collapseAll} /> Collapse all nodes (bundle wires)</label>
  </div>

  {#if ed.presentColors.length}
    <div class="section">
      <div class="sec-title">
        <span>Wire colors</span>
        {#if ed.disabledColors.size}
          <button class="ghost small" onclick={() => ed.disabledColors.clear()}>All</button>
        {/if}
      </div>
      <div class="chips">
        {#each ed.presentColors as c (c.key)}
          <button class={['chip', { off: ed.disabledColors.has(c.key) }]} onclick={() => toggleColor(c.key)} title="Toggle wires of this color">
            <span class="swatch" style:background={swatchBackground(c.color)}></span>
            {c.color ?? 'none'}
            <span class="faint">{c.count}</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}

  <div class="foot faint">
    {ed.visibleNodeIds.size} nodes · {ed.visibleWires.length}/{ed.wires.length} wires shown
  </div>
</div>

<style>
  .sidebar {
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow-y: auto;
  }
  .search {
    padding: 10px 10px 6px;
  }
  .pad {
    padding: 0 10px 6px;
  }
  .add {
    width: 100%;
    justify-content: center;
  }
  .add-row {
    display: flex;
    gap: 6px;
    margin-top: 6px;
  }
  .add-row button {
    flex: 1;
    justify-content: center;
  }
  .section {
    padding: 8px 10px;
    border-top: 1px solid var(--border);
  }
  .sec-title {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--muted);
    margin-bottom: 6px;
    min-height: 22px;
  }
  .focus-bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
    background: #1d2c40;
    border: 1px solid var(--accent-2);
    border-radius: 6px;
    padding: 4px 6px 4px 8px;
    margin-bottom: 6px;
    font-size: 12px;
  }
  .nodes {
    display: flex;
    flex-direction: column;
    gap: 1px;
    max-height: 40vh;
    overflow-y: auto;
  }
  .node-row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 2px 4px;
    border-radius: 5px;
  }
  .node-row:hover {
    background: var(--panel-2);
  }
  .node-row.sel {
    background: #1d2c40;
  }
  .node-row.dim .nname {
    color: var(--faint);
  }
  .ncolor {
    width: 8px;
    height: 8px;
    border-radius: 2px;
    flex: none;
  }
  .nname {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    padding: 3px 0;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    display: block;
  }
  .nname:hover:not(:disabled) {
    background: none;
    color: var(--accent);
  }
  .ni {
    font-size: 10px;
    font-weight: 700;
    color: #111;
    background: var(--warn);
    border-radius: 8px;
    padding: 0 5px;
  }
  .icon {
    background: none;
    border: 1px solid transparent;
    padding: 0 4px;
    color: var(--faint);
    font-size: 13px;
  }
  .icon:hover:not(:disabled) {
    color: var(--text);
    background: var(--panel-2);
  }
  .icon.on {
    color: var(--accent);
    background: transparent;
    border-color: transparent;
  }
  .toggle {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 3px 0;
    cursor: pointer;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .chip {
    padding: 2px 7px 2px 4px;
    font-size: 11.5px;
    border-radius: 12px;
    gap: 5px;
  }
  .chip.off {
    opacity: 0.4;
    text-decoration: line-through;
  }
  .wire-row {
    background: none;
    border: none;
    justify-content: flex-start;
    padding: 3px 4px;
  }
  .wl {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .empty {
    padding: 4px;
  }
  .foot {
    margin-top: auto;
    padding: 8px 10px;
    font-size: 11px;
    border-top: 1px solid var(--border);
  }
</style>
