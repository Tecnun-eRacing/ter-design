<script lang="ts">
  import { api } from '../lib/api';
  import { SOLID_PRESETS, STRIPE_PRESETS, swatchBackground } from '../lib/colors';
  import { session } from '../lib/session.svelte';
  import { ed } from '../lib/store.svelte';
  import { copyNodes, duplicateNodes } from '../lib/clipboard';

  const editable = $derived(session.role === 'edit');
  const sel = $derived(ed.selection);
  const node = $derived(sel?.kind === 'node' ? (ed.nodeById.get(sel.id) ?? null) : null);
  const connRef = $derived(sel?.kind === 'connector' ? (ed.connIndex.get(sel.id) ?? null) : null);
  const wire = $derived(sel?.kind === 'wire' ? (ed.wireById.get(sel.id) ?? null) : null);
  const multiNodes = $derived(ed.nodes.filter((n) => ed.selectedNodeIds.has(n.id)));

  async function deleteNodes(nodes: typeof multiNodes) {
    const real = nodes.filter((n) => !n.is_open);
    if (!real.length) return;
    if (!confirm(`Delete ${real.length} nodes with all their connectors and wires?\n\n${real.map((n) => n.name).join(', ')}`)) return;
    await ed.act(async () => {
      for (const n of real) await api.deleteNode(n.id);
    });
    ed.selectOnly(null);
  }

  const NODE_COLORS = ['#2a3242', '#3b4a6b', '#2f5d50', '#5b3b6b', '#6b4a2f', '#6b2f3a', '#2f5a6b', '#5a5a2f'];

  // add-connector form
  let cName = $state('');
  let cPart = $state('');
  let cPins = $state(4);

  /** Save a text field on change; reset the input if the request fails. */
  async function saveText(e: Event, current: string | null | undefined, send: (v: string) => Promise<unknown>, required = false) {
    const el = e.currentTarget as HTMLInputElement | HTMLTextAreaElement;
    const v = el.value.trim();
    const cur = current ?? '';
    if (v === cur) return;
    if (required && !v) {
      el.value = cur;
      return;
    }
    let ok = true;
    await ed.act(async () => {
      try {
        return await send(v);
      } catch (err) {
        ok = false;
        throw err;
      }
    });
    if (!ok) el.value = cur;
  }

  async function savePinCount(e: Event, id: string, current: number) {
    const el = e.currentTarget as HTMLInputElement;
    const v = Math.round(Number(el.value));
    if (!Number.isFinite(v) || v < 1 || v === current) {
      el.value = String(current);
      return;
    }
    let ok = true;
    await ed.act(async () => {
      try {
        return await api.patchConnector(id, { pin_count: v });
      } catch (err) {
        ok = false;
        throw err;
      }
    });
    if (!ok) el.value = String(current);
  }

  async function addConnector(e: SubmitEvent, nodeId: string) {
    e.preventDefault();
    if (!cName.trim() || cPins < 1) return;
    const c = await ed.act(() =>
      api.createConnector(nodeId, { name: cName.trim(), part_number: cPart.trim() || null, pin_count: Math.round(cPins) }),
    );
    if (c && c.id) {
      cName = '';
      cPart = '';
    }
  }

  async function deleteNode(id: string, name: string) {
    if (!confirm(`Delete node “${name}” with all its connectors and wires?`)) return;
    await ed.act(() => api.deleteNode(id));
    ed.selectOnly(null);
  }

  async function deleteConnector(id: string, name: string) {
    if (!confirm(`Delete connector “${name}” and all wires on its pins?`)) return;
    await ed.act(() => api.deleteConnector(id));
    ed.selectOnly(null);
  }

  async function deleteWire(id: string) {
    await ed.act(() => api.deleteWire(id));
    ed.selectOnly(null);
  }

  function setWireColor(id: string, color: string) {
    ed.act(() => api.patchWire(id, { color }));
  }

  function setNodeColor(id: string, color: string) {
    ed.act(() => api.patchNode(id, { color }));
  }

  function makeOpen(id: string) {
    const open = ed.openNode?.connectors[0]?.pins[0];
    if (!open) return;
    ed.act(() => api.patchWire(id, { to_pin: open.id }));
  }

  function swapEnds(id: string, from: string, to: string) {
    ed.act(() => api.patchWire(id, { from_pin: to, to_pin: from }));
  }

  function selectPinConnector(pinId: string) {
    const r = ed.pinIndex.get(pinId);
    if (r) ed.selectOnly({ kind: 'connector', id: r.conn.id });
  }

  /** Wire pins straight to the OPEN node (intentionally unterminated), without dragging across the canvas. */
  async function leaveOpen(pinIds: string[]) {
    const hid = ed.harnessId;
    if (!hid || !pinIds.length) return;
    await ed.act(async () => {
      for (const p of pinIds) await api.createWire(hid, { from_pin: p, to_pin: null });
    });
  }

  function pinPeers(pinId: string): string {
    const ws = ed.wiresByPin.get(pinId) ?? [];
    return ws.map((w) => ed.pinName(w.from_pin === pinId ? w.to_pin : w.from_pin, false)).join(', ');
  }
</script>

<div class="inspector">
  {#if multiNodes.length > 1}
    <div class="head">
      <span class="kind">Nodes</span>
      <h2>{multiNodes.length} selected</h2>
    </div>
    <p class="muted note">Drag any of them to move them together. Ctrl/Shift-click toggles a node; Shift-drag on empty space adds a box of nodes.</p>
    <div class="sub">
      {#each multiNodes as n (n.id)}
        <button class="list-row" onclick={() => ed.selectOnly({ kind: 'node', id: n.id })}>
          <span class="cn">{n.name}</span>
          <span class="muted pc">{n.connectors.length} conn</span>
        </button>
      {/each}
    </div>
    <div class="row-actions">
      <button class="small" onclick={() => copyNodes(multiNodes.filter((n) => !n.is_open))} title="Copy as JSON (Ctrl+C)">Copy</button>
      {#if editable}
        <button class="small" onclick={() => duplicateNodes(multiNodes.filter((n) => !n.is_open))} title="Duplicate (connectors and pin labels, not wires)">Duplicate</button>
      {/if}
    </div>
    {#if editable}
      <div class="danger-zone">
        <button class="danger small" onclick={() => deleteNodes(multiNodes)}>Delete {multiNodes.filter((n) => !n.is_open).length} nodes</button>
      </div>
    {/if}
  {:else if node}
    <div class="head">
      <span class="kind">Node</span>
      <h2>{node.name}</h2>
    </div>
    {#if node.is_open}
      <p class="muted note">
        The <b>OPEN</b> node stands for unterminated wire ends. A wire to OPEN pin 1 is an intentionally open wire (it silences the
        “unconnected pin” warning). It can be moved but not edited or deleted.
      </p>
      <p class="muted">{ed.wiresByPin.get(node.connectors[0]?.pins[0]?.id ?? '')?.length ?? 0} open wire(s).</p>
    {:else}
      <div class="form">
        <label class="field"
          >Name
          <input value={node.name} disabled={!editable} onchange={(e) => saveText(e, node.name, (v) => api.patchNode(node.id, { name: v }), true)} />
        </label>
        <label class="field"
          >Description
          <textarea
            value={node.description}
            disabled={!editable}
            onchange={(e) => saveText(e, node.description, (v) => api.patchNode(node.id, { description: v }))}
          ></textarea>
        </label>
        <div class="field-label">Header color</div>
        <div class="swatches">
          {#each NODE_COLORS as c (c)}
            <button
              class={['sw', { cur: (node.color ?? '') === c }]}
              style:background={c}
              disabled={!editable}
              title={c}
              aria-label="Color {c}"
              onclick={() => setNodeColor(node.id, c)}
            ></button>
          {/each}
          {#if editable}
            <input
              class="color-text"
              placeholder="css color"
              value={node.color ?? ''}
              onchange={(e) => saveText(e, node.color, (v) => api.patchNode(node.id, { color: v }))}
            />
          {/if}
        </div>
      </div>

      <label class="through-toggle" title="Inline wire-to-wire connector: every pin should have exactly 2 wires, one on each side">
        <input
          type="checkbox"
          checked={node.is_through}
          disabled={!editable}
          onchange={(e) => ed.act(() => api.patchNode(node.id, { is_through: (e.currentTarget as HTMLInputElement).checked }))}
        />
        Pass-through <span class="faint">(inline connector: 2 wires per pin)</span>
      </label>

      <div class="row-actions">
        <button class="small" onclick={() => copyNodes([node])} title="Copy as JSON (Ctrl+C); paste with Ctrl+V in any harness">Copy</button>
        {#if editable}
          <button class="small" onclick={() => duplicateNodes([node])} title="Duplicate (connectors and pin labels, not wires)">Duplicate</button>
        {/if}
      </div>

      <div class="sub">
        <div class="sub-title">Connectors <span class="faint">{node.connectors.length}</span></div>
        {#each node.connectors as c (c.id)}
          <button class="list-row" onclick={() => ed.selectOnly({ kind: 'connector', id: c.id })}>
            <span class="cn">{c.name}</span>
            <span class="faint mono">{c.part_number ?? ''}</span>
            <span class="muted pc">{c.pin_count}p</span>
          </button>
        {:else}
          <div class="faint">No connectors.</div>
        {/each}
      </div>

      {#if editable}
        <form class="sub add-conn" onsubmit={(e) => addConnector(e, node.id)}>
          <div class="sub-title">Add connector</div>
          <div class="grid3">
            <input placeholder="Name (J1)" bind:value={cName} />
            <input placeholder="Part number" bind:value={cPart} />
            <input type="number" min="1" max="500" bind:value={cPins} title="Pin count" />
          </div>
          <button class="primary small" type="submit" disabled={!cName.trim() || cPins < 1}>Add connector</button>
        </form>
        <div class="danger-zone">
          <button class="danger small" onclick={() => deleteNode(node.id, node.name)}>Delete node</button>
        </div>
      {/if}
    {/if}
  {:else if connRef}
    {const c = $derived(connRef.conn)}
    <div class="head">
      <span class="kind">Connector</span>
      <h2>{connRef.node.name}.{c.name}</h2>
      <button class="ghost small" onclick={() => ed.selectOnly({ kind: 'node', id: connRef.node.id })}>↑ node</button>
    </div>
    {#if connRef.node.is_open}
      <p class="muted note">This is the OPEN node's connector; it cannot be edited.</p>
    {:else}
      <div class="form">
        <div class="grid2">
          <label class="field"
            >Name
            <input value={c.name} disabled={!editable} onchange={(e) => saveText(e, c.name, (v) => api.patchConnector(c.id, { name: v }), true)} />
          </label>
          <label class="field"
            >Pins
            <input type="number" min="1" value={c.pin_count} disabled={!editable} onchange={(e) => savePinCount(e, c.id, c.pin_count)} />
          </label>
        </div>
        <label class="field"
          >Part number
          <input
            value={c.part_number ?? ''}
            disabled={!editable}
            onchange={(e) => saveText(e, c.part_number, (v) => api.patchConnector(c.id, { part_number: v }))}
          />
        </label>
      </div>
    {/if}
    {const unwired = $derived(c.pins.filter((p) => !(ed.wiresByPin.get(p.id)?.length)).map((p) => p.id))}
    <div class="sub">
      <div class="sub-title pins-title">
        <span>Pins</span>
        {#if editable && !connRef.node.is_open && unwired.length}
          <button class="small" onclick={() => leaveOpen(unwired)} title="Wire every unconnected pin of this connector to OPEN">
            Leave all {unwired.length} unwired open
          </button>
        {/if}
      </div>
      <div class="pins">
        {#each c.pins as p (p.id)}
          {const sev = $derived(ed.issuePins.get(p.id))}
          {const peers = $derived(pinPeers(p.id))}
          <div class="pin-row">
            <span class="pn mono">{p.number}</span>
            {#if connRef.node.is_open}
              <span class="muted">open ends</span>
            {:else}
              <input
                value={p.label ?? ''}
                placeholder="label"
                disabled={!editable}
                onchange={(e) => saveText(e, p.label, (v) => api.patchPin(p.id, { label: v }))}
              />
            {/if}
            <span class="sev {sev ?? ''}" title={sev ? ed.issues.filter((i) => i.pin_ids.includes(p.id)).map((i) => i.message).join('\n') : ''}></span>
            {#if !peers && editable && !connRef.node.is_open}
              <div class="peers">
                <button class="tiny" onclick={() => leaveOpen([p.id])} title="Add a wire from this pin to the OPEN node">leave open</button>
              </div>
            {:else}
              <div class="peers faint" title={peers}>{peers ? '→ ' + peers : '—'}</div>
            {/if}
          </div>
        {/each}
      </div>
    </div>
    {#if editable && !connRef.node.is_open}
      <div class="danger-zone">
        <button class="danger small" onclick={() => deleteConnector(c.id, c.name)}>Delete connector</button>
      </div>
    {/if}
  {:else if wire}
    {const toOpen = $derived(ed.isOpenPin(wire.to_pin))}
    <div class="head">
      <span class="kind">Wire</span>
      <span class="swatch big" style:background={swatchBackground(wire.color)}></span>
      <h2>{wire.label || '(unlabelled)'}</h2>
    </div>
    <div class="ends">
      <button class="end" onclick={() => selectPinConnector(wire.from_pin)}>
        <span class="faint">from</span>
        {ed.pinName(wire.from_pin)}
      </button>
      <button class={['end', { open: toOpen }]} onclick={() => selectPinConnector(wire.to_pin)}>
        <span class="faint">to</span>
        {toOpen ? 'OPEN (unterminated)' : ed.pinName(wire.to_pin)}
      </button>
      {#if editable}
        <div class="end-actions">
          {#if !toOpen}
            <button class="small" onclick={() => swapEnds(wire.id, wire.from_pin, wire.to_pin)} title="Swap from / to">⇄ Swap</button>
            <button class="small" onclick={() => makeOpen(wire.id)} title="Disconnect the 'to' end (wire it to OPEN)">Make open</button>
          {/if}
        </div>
      {/if}
    </div>
    {#if ed.issueWires.get(wire.id)}
      <div class="issues">
        {#each ed.issues.filter((i) => i.wire_ids.includes(wire.id)) as i, idx (idx)}
          <div class="issue {i.severity}">{i.message}</div>
        {/each}
      </div>
    {/if}
    <div class="form">
      <label class="field"
        >Color
        <input
          value={wire.color ?? ''}
          placeholder="e.g. red, #f80, red/black"
          disabled={!editable}
          onchange={(e) => saveText(e, wire.color, (v) => api.patchWire(wire.id, { color: v }))}
        />
      </label>
      {#if editable}
        <div class="swatches">
          {#each [...SOLID_PRESETS, ...STRIPE_PRESETS] as c (c)}
            <button
              class={['sw', { cur: (wire.color ?? '').toLowerCase() === c }]}
              style:background={swatchBackground(c)}
              title={c}
              aria-label="Color {c}"
              onclick={() => setWireColor(wire.id, c)}
            ></button>
          {/each}
          <button class="sw none" title="No color" aria-label="No color" onclick={() => setWireColor(wire.id, '')}>∅</button>
        </div>
      {/if}
      <div class="grid2">
        <label class="field"
          >Gauge
          <input
            value={wire.gauge ?? ''}
            placeholder="0.5mm² / 20AWG"
            disabled={!editable}
            onchange={(e) => saveText(e, wire.gauge, (v) => api.patchWire(wire.id, { gauge: v }))}
          />
        </label>
        <label class="field"
          >Label
          <input value={wire.label ?? ''} disabled={!editable} onchange={(e) => saveText(e, wire.label, (v) => api.patchWire(wire.id, { label: v }))} />
        </label>
      </div>
      <label class="check">
        <input
          type="checkbox"
          checked={wire.multiwire}
          disabled={!editable}
          onchange={(e) => ed.act(() => api.patchWire(wire.id, { multiwire: (e.currentTarget as HTMLInputElement).checked }))}
        />
        <span>
          Multiwire
          <span class="hint">allow several wires on the same pin without warning</span>
        </span>
      </label>
      <label class="field"
        >Notes
        <textarea value={wire.notes ?? ''} disabled={!editable} onchange={(e) => saveText(e, wire.notes, (v) => api.patchWire(wire.id, { notes: v }))}
        ></textarea>
      </label>
    </div>
    {#if editable}
      <div class="danger-zone">
        <button class="danger small" onclick={() => deleteWire(wire.id)}>Delete wire</button>
      </div>
    {/if}
  {:else}
    <div class="empty">
      <div class="kind">Inspector</div>
      <p class="muted">Select a node header, a connector title or a wire on the canvas.</p>
      {#if editable}
        <ul class="faint tips">
          <li>Drag a node by its header to move it.</li>
          <li>Drag from a pin dot to another pin to draw a wire.</li>
          <li>Drop on empty space to create an open wire.</li>
          <li>Wheel to zoom, drag the background to pan, <b>F</b> to fit.</li>
        </ul>
      {/if}
      {#if ed.full}
        <div class="stats faint">
          {ed.nodes.length - 1} nodes · {ed.nodes.reduce((s, n) => s + n.connectors.length, 0) - 1} connectors · {ed.wires.length} wires
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .inspector {
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .kind {
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--accent);
    background: #1d2c40;
    border-radius: 4px;
    padding: 2px 6px;
  }
  h2 {
    font-size: 15px;
    margin: 0;
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .note {
    line-height: 1.5;
    margin: 0;
  }
  .form {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .field-label {
    font-size: 11px;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    margin-bottom: -6px;
  }
  .grid2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .grid3 {
    display: grid;
    grid-template-columns: 1fr 1fr 64px;
    gap: 6px;
  }
  .sub {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }
  .sub-title {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--muted);
    font-weight: 600;
    margin-bottom: 2px;
  }
  .add-conn {
    gap: 8px;
  }
  .add-conn button {
    align-self: flex-start;
  }
  .list-row {
    display: flex;
    gap: 8px;
    justify-content: flex-start;
    background: var(--bg-2);
    border-color: var(--border);
  }
  .list-row .cn {
    font-weight: 600;
  }
  .list-row .pc {
    margin-left: auto;
  }
  .swatches {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    align-items: center;
  }
  .sw {
    width: 20px;
    height: 20px;
    padding: 0;
    border-radius: 4px;
    border: 1px solid #0008;
    box-shadow: inset 0 0 0 1px #ffffff22;
    justify-content: center;
    font-size: 11px;
  }
  .sw.cur {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .sw.none {
    background: var(--bg-2);
    color: var(--muted);
  }
  .color-text {
    width: 100px;
    padding: 2px 6px;
    font-size: 12px;
  }
  .swatch.big {
    width: 18px;
    height: 18px;
  }
  .pins {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .pin-row {
    display: grid;
    grid-template-columns: 28px 1fr 10px;
    align-items: center;
    gap: 6px;
  }
  .pin-row input {
    padding: 3px 6px;
  }
  .pn {
    text-align: right;
    color: var(--muted);
    font-size: 12px;
  }
  .peers {
    grid-column: 2 / 4;
    font-size: 11px;
    margin: -1px 0 3px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pins-title {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
  }
  .pins-title button {
    text-transform: none;
    letter-spacing: 0;
    font-weight: 500;
  }
  .tiny {
    padding: 0 6px;
    font-size: 11px;
    line-height: 16px;
  }
  .sev {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  .sev.warning {
    background: var(--warn);
  }
  .sev.error {
    background: var(--err);
  }
  .ends {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .end {
    justify-content: flex-start;
    background: var(--bg-2);
    border-color: var(--border);
    white-space: normal;
    text-align: left;
    font-family: var(--mono);
    font-size: 12px;
  }
  .end.open {
    border-style: dashed;
  }
  .end span {
    font-family: var(--sans);
    width: 30px;
    flex: none;
  }
  .end-actions {
    display: flex;
    gap: 6px;
  }
  .issues {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .issue {
    font-size: 12px;
    padding: 5px 8px;
    border-radius: 5px;
    border-left: 3px solid var(--warn);
    background: #2a2316;
  }
  .issue.error {
    border-color: var(--err);
    background: #2a1a1c;
  }
  .check {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    cursor: pointer;
  }
  .check input {
    margin-top: 2px;
  }
  .hint {
    display: block;
    font-size: 11px;
    color: var(--faint);
  }
  .through-toggle {
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
  }
  .row-actions {
    display: flex;
    gap: 6px;
  }
  .danger-zone {
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }
  .empty p {
    line-height: 1.5;
  }
  .tips {
    padding-left: 18px;
    line-height: 1.7;
    margin: 0;
  }
  .stats {
    margin-top: 14px;
    font-size: 12px;
  }
</style>
