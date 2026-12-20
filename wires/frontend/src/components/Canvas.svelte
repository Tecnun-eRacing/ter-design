<script lang="ts">
  import { untrack } from 'svelte';
  import { api } from '../lib/api';
  import { contrastText, parseColor, colorKey } from '../lib/colors';
  import { snap, wireCurve, type Anchor } from '../lib/geometry';
  import { session, toastError } from '../lib/session.svelte';
  import { ed, type DrawBundle } from '../lib/store.svelte';
  import type { Node, Wire } from '../lib/types';
  import NodeBox from './NodeBox.svelte';
  import WirePath from './WirePath.svelte';

  let svg = $state<SVGSVGElement | null>(null);
  let cw = $state(0);
  let ch = $state(0);

  const editable = $derived(session.role === 'edit');
  const vw = $derived(Math.max(1, cw) / ed.view.k);
  const vh = $derived(Math.max(1, ch) / ed.view.k);
  const viewBox = $derived(`${ed.view.x} ${ed.view.y} ${vw} ${vh}`);

  const visibleNodes = $derived(ed.nodes.filter((n) => ed.visibleNodeIds.has(n.id)));
  // draw selected nodes last so they sit on top
  const orderedNodes = $derived.by(() => {
    const sel = ed.selectedNodeIds;
    if (!sel.size) return visibleNodes;
    return [...visibleNodes.filter((n) => !sel.has(n.id)), ...visibleNodes.filter((n) => sel.has(n.id))];
  });
  const realNodeCount = $derived(ed.nodes.filter((n) => !n.is_open).length);

  $effect(() => {
    ed.canvasW = cw;
    ed.canvasH = ch;
    if (cw > 0 && ch > 0 && untrack(() => !!ed.full && (ed.pendingFit || ed.autoFit))) {
      ed.pendingFit = false;
      // wait for the grid layout to settle before measuring
      requestAnimationFrame(() => requestAnimationFrame(() => ed.fit()));
    }
  });

  // wheel zoom (non-passive so we can preventDefault)
  $effect(() => {
    const el = svg;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const r = el.getBoundingClientRect();
      const dy = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
      ed.zoomAt(e.clientX - r.left, e.clientY - r.top, Math.exp(-dy * 0.0015));
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  });

  function toWorld(e: { clientX: number; clientY: number }) {
    const r = svg!.getBoundingClientRect();
    return ed.screenToWorld(e.clientX - r.left, e.clientY - r.top);
  }

  /** Canvas pointer handlers preventDefault (no focus change), so drop focus from inspector inputs
   *  by hand: commits their edits and lets Ctrl+C / Ctrl+V reach the canvas. */
  function blurFields() {
    const a = document.activeElement as HTMLElement | null;
    if (a && a !== document.body && a.blur) a.blur();
  }

  /** Generic window-level drag helper. */
  function track(onMove: (e: PointerEvent) => void, onUp: (e: PointerEvent) => void) {
    ed.busy = true;
    const move = (e: PointerEvent) => onMove(e);
    const up = (e: PointerEvent) => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('pointercancel', up);
      ed.busy = false;
      onUp(e);
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
    window.addEventListener('pointercancel', up);
  }

  // ---------- pan / box select ----------
  /** Shift/Ctrl-drag on empty space: rubber-band rectangle in world coords. */
  let box = $state<{ x0: number; y0: number; x1: number; y1: number } | null>(null);

  function bgDown(e: PointerEvent) {
    if (e.button !== 0 && e.button !== 1) return;
    e.preventDefault();
    blurFields();
    if (e.button === 0 && (e.shiftKey || e.ctrlKey || e.metaKey)) {
      boxSelect(e);
      return;
    }
    const start = { cx: e.clientX, cy: e.clientY, x: ed.view.x, y: ed.view.y };
    let moved = false;
    track(
      (ev) => {
        const dx = ev.clientX - start.cx;
        const dy = ev.clientY - start.cy;
        if (Math.abs(dx) + Math.abs(dy) > 3) {
          moved = true;
          ed.autoFit = false;
        }
        ed.view = { x: start.x - dx / ed.view.k, y: start.y - dy / ed.view.k, k: ed.view.k };
      },
      () => {
        if (!moved) ed.selectOnly(null);
      },
    );
  }

  function boxSelect(e: PointerEvent) {
    const p = toWorld(e);
    const keep = [...ed.selectedNodeIds];
    box = { x0: p.x, y0: p.y, x1: p.x, y1: p.y };
    track(
      (ev) => {
        const q = toWorld(ev);
        if (box) box = { ...box, x1: q.x, y1: q.y };
      },
      () => {
        const b = box;
        box = null;
        if (!b) return;
        const x0 = Math.min(b.x0, b.x1), x1 = Math.max(b.x0, b.x1);
        const y0 = Math.min(b.y0, b.y1), y1 = Math.max(b.y0, b.y1);
        if (x1 - x0 < 3 && y1 - y0 < 3) return; // just a modifier-click on empty space
        const hit = visibleNodes
          .filter((n) => {
            const r = ed.nodeRect(n);
            return r.x < x1 && r.x + r.w > x0 && r.y < y1 && r.y + r.h > y0;
          })
          .map((n) => n.id);
        ed.setNodeSelection([...new Set([...keep, ...hit])]);
      },
    );
  }

  // ---------- node drag (moves every selected node together) ----------
  function nodeDown(e: PointerEvent, node: Node) {
    if (e.button !== 0) return;
    e.stopPropagation();
    e.preventDefault();
    blurFields();
    ed.autoFit = false;
    const additive = e.shiftKey || e.ctrlKey || e.metaKey;
    const wasSelected = ed.selectedNodeIds.has(node.id);
    if (additive) {
      ed.toggleNodeSelected(node.id);
      if (wasSelected) return; // removed from the selection: nothing to drag
    } else if (!wasSelected) {
      ed.selectOnly({ kind: 'node', id: node.id });
    } else {
      ed.selection = { kind: 'node', id: node.id }; // keep the group, show this one in the inspector
    }
    if (!editable) return;
    const group = ed.nodes.filter((n) => ed.selectedNodeIds.has(n.id));
    const starts = group.map((n) => ({ n, x: n.x, y: n.y }));
    const start = { cx: e.clientX, cy: e.clientY };
    let moved = false;
    track(
      (ev) => {
        const dx = (ev.clientX - start.cx) / ed.view.k;
        const dy = (ev.clientY - start.cy) / ed.view.k;
        for (const s of starts) {
          const nx = snap(s.x + dx);
          const ny = snap(s.y + dy);
          if (nx !== s.n.x || ny !== s.n.y) {
            s.n.x = nx;
            s.n.y = ny;
            moved = true;
          }
        }
      },
      () => {
        if (!moved) {
          // plain click on a member of a group: narrow the selection to it
          if (!additive && wasSelected && group.length > 1) ed.selectOnly({ kind: 'node', id: node.id });
          return;
        }
        const changed = starts.filter((s) => s.n.x !== s.x || s.n.y !== s.y);
        Promise.all(changed.map((s) => api.patchNode(s.n.id, { x: s.n.x, y: s.n.y }))).catch((err) => {
          toastError(err);
          ed.reload().catch(() => {});
        });
      },
    );
  }

  // ---------- wire creation ----------
  function pinDown(e: PointerEvent, pinId: string) {
    if (e.button !== 0) return;
    e.stopPropagation();
    e.preventDefault();
    const ref = ed.pinIndex.get(pinId);
    if (!editable) {
      if (ref) ed.selectOnly({ kind: 'connector', id: ref.conn.id });
      return;
    }
    const p = toWorld(e);
    ed.draft = { fromPin: pinId, x: p.x, y: p.y };
    track(
      (ev) => {
        const q = toWorld(ev);
        if (ed.draft) ed.draft = { ...ed.draft, x: q.x, y: q.y };
      },
      (ev) => {
        if (!ed.draft) return; // cancelled with Esc
        const from = pinId;
        ed.draft = null;
        const el = document.elementFromPoint(ev.clientX, ev.clientY);
        const pinEl = el?.closest('[data-pin-id]') as HTMLElement | SVGElement | null;
        const harnessId = ed.harnessId;
        if (!harnessId) return;
        if (pinEl) {
          const to = pinEl.getAttribute('data-pin-id');
          if (!to || to === from) {
            if (ref) ed.selectOnly({ kind: 'connector', id: ref.conn.id });
            return;
          }
          createWire(harnessId, from, to);
        } else if (el?.closest('[data-bg]')) {
          createWire(harnessId, from, null);
        }
      },
    );
  }

  async function createWire(harnessId: string, from: string, to: string | null) {
    const w = await ed.act(() => api.createWire(harnessId, { from_pin: from, to_pin: to }));
    if (w && w.id) ed.selectOnly({ kind: 'wire', id: w.id });
  }

  const draftPath = $derived.by(() => {
    const d = ed.draft;
    if (!d) return null;
    const ref = ed.pinIndex.get(d.fromPin);
    if (!ref) return null;
    const r = ed.nodeRect(ref.node);
    const l = ed.layouts.get(ref.node.id);
    const py = r.y + (l?.pinY.get(d.fromPin) ?? 15);
    const right = d.x >= r.x + r.w / 2;
    const a: Anchor = { x: right ? r.x + r.w : r.x, y: py, side: right ? 'right' : 'left' };
    const b: Anchor = { x: d.x, y: d.y, side: right ? 'left' : 'right' };
    return wireCurve(a, b).d;
  });

  // ---------- wires ----------
  function selectWire(e: PointerEvent, w: Wire) {
    e.stopPropagation();
    ed.selectOnly({ kind: 'wire', id: w.id });
  }

  function bundleColor(b: DrawBundle): string {
    const keys = new Set(b.wires.map((w) => colorKey(w.color)));
    if (keys.size === 1) return parseColor(b.wires[0].color).primary;
    return '#9aa4b2';
  }

  function bundleIssue(b: DrawBundle) {
    let sev: 'warning' | 'error' | null = null;
    for (const w of b.wires) {
      const s = ed.issueWires.get(w.id);
      if (s === 'error') return 'error';
      if (s) sev = 'warning';
    }
    return sev;
  }

  const labels = $derived.by(() => {
    const out: { id: string; x: number; y: number; text: string; color: string; fg: string }[] = [];
    for (const d of ed.drawables.singles) {
      const w = d.wire;
      const show =
        ed.showLabels || ed.hoverWire === w.id || (ed.selection?.kind === 'wire' && ed.selection.id === w.id) || ed.highlight.wires.has(w.id);
      if (!show) continue;
      const text = w.label || w.color || '';
      if (!text) continue;
      const mid = wireCurve(d.a, d.b).mid;
      const c = parseColor(w.color);
      out.push({ id: w.id, x: mid.x, y: mid.y, text, color: c.primary, fg: contrastText(c.primary) });
    }
    return out;
  });
</script>

<div class={['canvas', { drafting: !!ed.draft }]} bind:clientWidth={cw} bind:clientHeight={ch}>
  <svg
    bind:this={svg}
    onpointermove={(e) => (ed.mouseWorld = toWorld(e))}
    onpointerleave={() => (ed.mouseWorld = null)}
    {viewBox} preserveAspectRatio="xMinYMin meet" role="application" aria-label="Harness canvas">
    <defs>
      <pattern id="dot-grid" width="20" height="20" patternUnits="userSpaceOnUse">
        <circle cx="1" cy="1" r="1" fill="#262d39" />
      </pattern>
      <pattern id="dot-grid-major" width="100" height="100" patternUnits="userSpaceOnUse">
        <rect width="100" height="100" fill="url(#dot-grid)" />
        <circle cx="1" cy="1" r="1.6" fill="#323a48" />
      </pattern>
      <filter id="wire-glow" x="-20%" y="-20%" width="140%" height="140%">
        <feGaussianBlur stdDeviation="3" />
      </filter>
    </defs>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <rect data-bg="1" class="bg" x={ed.view.x} y={ed.view.y} width={vw} height={vh} fill="url(#dot-grid-major)" onpointerdown={bgDown} />

    <g class="bundles">
      {#each ed.drawables.bundles as b (b.key)}
        {const curve = $derived(wireCurve(b.a, b.b))}
        {const width = $derived(4 + Math.min(b.wires.length, 14) * 0.9)}
        {const issue = $derived(ed.showIssues ? bundleIssue(b) : null)}
        {const faded = $derived(ed.highlight.active && !b.wires.some((w) => ed.highlight.wires.has(w.id)))}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <g
          class={['bundle', { faded }]}
          onpointerenter={() => (ed.hoverBundle = b.key)}
          onpointerleave={() => {
            if (ed.hoverBundle === b.key) ed.hoverBundle = null;
          }}
        >
          {#if issue}
            <path d={curve.d} stroke={issue === 'error' ? '#f0544f' : '#f0a030'} stroke-width={width + 8} filter="url(#wire-glow)" opacity="0.5" />
          {/if}
          <path d={curve.d} stroke="#0a0c10" stroke-width={width + 2.5} />
          <path d={curve.d} stroke={bundleColor(b)} stroke-width={width} opacity="0.9" />
          <path d={curve.d} stroke="#ffffff22" stroke-width={width * 0.35} />
          <g transform="translate({curve.mid.x},{curve.mid.y})" class="count">
            <rect x={-13} y={-9} width={26} height={18} rx={9} />
            <text y={4} text-anchor="middle">{b.wires.length}</text>
          </g>
          <title>{b.wires.length} wire{b.wires.length === 1 ? '' : 's'}: {ed.nodeById.get(b.nodeA)?.name} ↔ {ed.nodeById.get(b.nodeB)?.name}</title>
        </g>
      {/each}
    </g>

    <g class="wires">
      {#each ed.drawables.singles as d (d.wire.id)}
        <WirePath
          wire={d.wire}
          a={d.a}
          b={d.b}
          selected={ed.selection?.kind === 'wire' && ed.selection.id === d.wire.id}
          highlighted={ed.highlight.wires.has(d.wire.id) || ed.searchMatch.wires.has(d.wire.id)}
          faded={(ed.highlight.active && !ed.highlight.wires.has(d.wire.id)) ||
            (ed.searchMatch.active && !ed.highlight.active && !ed.searchMatch.wires.has(d.wire.id) && !ed.searchMatch.pins.has(d.wire.from_pin) && !ed.searchMatch.pins.has(d.wire.to_pin))}
          issue={ed.showIssues ? (ed.issueWires.get(d.wire.id) ?? null) : null}
          flash={ed.flash?.wires.has(d.wire.id) ?? false}
          toOpen={ed.isOpenPin(d.wire.to_pin)}
          onselect={(e) => selectWire(e, d.wire)}
          onhover={(on) => {
            if (on) ed.hoverWire = d.wire.id;
            else if (ed.hoverWire === d.wire.id) ed.hoverWire = null;
          }}
        />
      {/each}
    </g>

    <g class="nodes">
      {#each orderedNodes as node (node.id)}
        {const layout = $derived(ed.layouts.get(node.id))}
        {#if layout}
          <NodeBox {node} {layout} {editable} onheaderdown={(e) => nodeDown(e, node)} onpindown={pinDown} />
        {/if}
      {/each}
    </g>

    <g class="labels">
      {#each labels as l (l.id)}
        {const tw = $derived(Math.min(180, l.text.length * 6.4 + 12))}
        <g transform="translate({l.x},{l.y})">
          <rect x={-tw / 2} y={-9} width={tw} height={18} rx={4} fill={l.color} stroke="#0a0c10" stroke-width="1.5" />
          <text y={4} text-anchor="middle" style:fill={l.fg}>{l.text.length > 28 ? l.text.slice(0, 27) + '…' : l.text}</text>
        </g>
      {/each}
    </g>

    {#if draftPath}
      <path class="draft" d={draftPath} />
    {/if}

    {#if box}
      <rect
        class="box"
        x={Math.min(box.x0, box.x1)}
        y={Math.min(box.y0, box.y1)}
        width={Math.abs(box.x1 - box.x0)}
        height={Math.abs(box.y1 - box.y0)}
      />
    {/if}
  </svg>

  {#if realNodeCount === 0 && ed.full}
    <div class="hint">
      {#if editable}
        Empty harness. Use <b>Add node</b> in the sidebar, add connectors in the inspector, then drag from a pin dot to another pin to draw a wire.
      {:else}
        This harness has no nodes yet.
      {/if}
    </div>
  {/if}

  {#if ed.draft}
    <div class="draft-hint">Release on a pin to connect · release on empty space for an open wire · Esc to cancel</div>
  {/if}
</div>

<style>
  .canvas {
    position: absolute;
    inset: 0;
    background: #0d1014;
    overflow: hidden;
  }
  svg {
    display: block;
    width: 100%;
    height: 100%;
    user-select: none;
    touch-action: none;
  }
  .bg {
    cursor: default;
  }
  .canvas.drafting .bg {
    cursor: crosshair;
  }
  path {
    fill: none;
    stroke-linecap: round;
  }
  .bundle {
    transition: opacity 0.15s;
    cursor: default;
  }
  .bundle.faded {
    opacity: 0.12;
  }
  .count rect {
    fill: #1e242e;
    stroke: #5d6676;
  }
  .count text,
  .labels text {
    font-family: var(--sans);
    font-size: 10.5px;
    font-weight: 650;
    fill: #dde3ec;
    pointer-events: none;
  }
  .labels {
    pointer-events: none;
  }
  .labels text {
    font-weight: 600;
  }
  .draft {
    stroke: var(--accent);
    stroke-width: 2.4;
    stroke-dasharray: 6 5;
    pointer-events: none;
    animation: march 0.6s linear infinite;
  }
  @keyframes march {
    to {
      stroke-dashoffset: -11;
    }
  }
  .hint {
    position: absolute;
    left: 50%;
    top: 40%;
    transform: translate(-50%, -50%);
    max-width: 420px;
    text-align: center;
    color: var(--muted);
    background: #151a21cc;
    border: 1px dashed var(--border-2);
    border-radius: 8px;
    padding: 16px 20px;
    pointer-events: none;
    line-height: 1.5;
  }
  .box {
    fill: #4c8dff18;
    stroke: var(--accent);
    stroke-width: 1;
    stroke-dasharray: 4 3;
    vector-effect: non-scaling-stroke;
    pointer-events: none;
  }
  .draft-hint {
    position: absolute;
    left: 50%;
    bottom: 12px;
    transform: translateX(-50%);
    font-size: 12px;
    color: #cfe3ff;
    background: #1b2a3f;
    border: 1px solid var(--accent-2);
    border-radius: 14px;
    padding: 4px 12px;
    pointer-events: none;
  }
</style>
