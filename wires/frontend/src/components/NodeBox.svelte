<script lang="ts">
  import { contrastText, parseColor } from '../lib/colors';
  import { CONN_TITLE_H, HEADER_H, PIN_H, truncate, type NodeLayout } from '../lib/geometry';
  import { ed } from '../lib/store.svelte';
  import type { Node } from '../lib/types';

  let {
    node,
    layout,
    editable,
    onheaderdown,
    onpindown,
  }: {
    node: Node;
    layout: NodeLayout;
    editable: boolean;
    onheaderdown: (e: PointerEvent) => void;
    onpindown: (e: PointerEvent, pinId: string) => void;
  } = $props();

  const w = $derived(layout.w);
  const h = $derived(layout.h);
  const headerFill = $derived(node.is_open ? '#1b2029' : node.color && node.color.trim() ? node.color : '#2a3242');
  const headerText = $derived(node.is_open ? '#a7b0bf' : node.color && node.color.trim() ? contrastText(node.color) : '#e6ebf2');
  const selected = $derived(ed.selectedNodeIds.has(node.id));
  const faded = $derived(ed.searchMatch.active && !ed.searchMatch.nodes.has(node.id));
  const matched = $derived(ed.searchMatch.active && ed.searchMatch.nodes.has(node.id));
  const pinCount = $derived(node.connectors.reduce((s, c) => s + c.pins.length, 0));
  const headerPath = $derived(
    layout.collapsed
      ? `M0,8 a8,8 0 0 1 8,-8 h${w - 16} a8,8 0 0 1 8,8 v${HEADER_H - 16} a8,8 0 0 1 -8,8 h${-(w - 16)} a8,8 0 0 1 -8,-8 z`
      : `M0,8 a8,8 0 0 1 8,-8 h${w - 16} a8,8 0 0 1 8,8 v${HEADER_H - 8} h${-w} z`,
  );
  const maxChars = $derived(Math.floor((w - 36) / 6.4));

  function connLayout(id: string) {
    return layout.connectors.find((c) => c.id === id);
  }

  function dotFill(pinId: string): string {
    const ws = ed.wiresByPin.get(pinId);
    if (!ws || !ws.length) return '#0f1216';
    return parseColor(ws[0].color).primary;
  }

  function pinIssueText(pinId: string): string {
    return ed.issues
      .filter((i) => i.pin_ids.includes(pinId))
      .map((i) => i.message)
      .join('\n');
  }

  function selectConnector(e: PointerEvent, id: string) {
    e.stopPropagation();
    ed.selectOnly({ kind: 'connector', id });
  }
</script>

<g
  class={['node', { selected, faded, matched, open: node.is_open, through: node.is_through, collapsed: layout.collapsed }]}
  transform="translate({node.x},{node.y})"
>
  <rect class="shadow" x={2} y={4} width={w} height={h} rx={8} />
  <rect class="body" width={w} height={h} rx={8} />

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <g class={['header', { draggable: editable }]} onpointerdown={onheaderdown}>
    <path d={headerPath} fill={headerFill} />
    <text x={10} y={HEADER_H / 2 + 4.5} style:fill={headerText} class="hname">
      {truncate(node.name, layout.collapsed ? 18 : node.is_open ? 10 : node.is_through ? 20 : 26)}
    </text>
    {#if layout.collapsed}
      <text x={w - 10} y={HEADER_H / 2 + 4} style:fill={headerText} class="hmeta" text-anchor="end">{node.is_through ? '⇄ ' : ''}{pinCount}p</text>
    {:else if node.is_through}
      <text x={w - 10} y={HEADER_H / 2 + 4} style:fill={headerText} class="hmeta" text-anchor="end">⇄ thru</text>
    {:else if !node.is_open && node.connectors.length === 0}
      <text x={w / 2} y={HEADER_H + 16} class="empty" text-anchor="middle">no connectors</text>
    {/if}
    <title>{node.name}{node.is_through ? '\nPass-through: each pin expects 2 wires (one per side)' : ''}{node.description ? '\n' + node.description : ''}</title>
  </g>

  {#if !layout.collapsed}
    {#each node.connectors as conn (conn.id)}
      {const cl = $derived(connLayout(conn.id))}
      {#if cl}
        {const csel = $derived(ed.selection?.kind === 'connector' && ed.selection.id === conn.id)}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <g class={['ctitle', { csel, cmatch: ed.searchMatch.conns.has(conn.id) }]} onpointerdown={(e) => selectConnector(e, conn.id)}>
          <rect x={6} y={cl.y} width={w - 12} height={CONN_TITLE_H - 2} rx={4} />
          <text x={12} y={cl.y + 14} class="cname">{truncate(conn.name, 16)}</text>
          {#if conn.part_number}
            <text x={w - 12} y={cl.y + 14} class="cpn" text-anchor="end">{truncate(conn.part_number, 16)}</text>
          {/if}
        </g>
      {/if}
      {#each conn.pins as pin (pin.id)}
        {const py = $derived(layout.pinY.get(pin.id) ?? 0)}
        {const issue = $derived(ed.showIssues ? ed.issuePins.get(pin.id) : undefined)}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <g
          class={['pin', { hl: ed.highlight.pins.has(pin.id), pmatch: ed.searchMatch.pins.has(pin.id), target: ed.draft && ed.hoverPin === pin.id && ed.draft.fromPin !== pin.id, flash: ed.flash?.pins.has(pin.id) }]}
          data-pin-id={pin.id}
          onpointerenter={() => (ed.hoverPin = pin.id)}
          onpointerleave={() => {
            if (ed.hoverPin === pin.id) ed.hoverPin = null;
          }}
          onpointerdown={(e) => selectConnector(e, conn.id)}
        >
          <rect class="row" x={1} y={py - PIN_H / 2} width={w - 2} height={PIN_H} />
          {#if node.is_open}
            <text x={w / 2} y={py + 4} class="plabel" text-anchor="middle">open ends · {ed.wiresByPin.get(pin.id)?.length ?? 0}</text>
          {:else}
            <text x={14} y={py + 4} class="plabel"
              ><tspan class="pnum">{pin.number}</tspan><tspan class="sep"> · </tspan><tspan class={{ nolabel: !pin.label }}
                >{truncate(pin.label ?? '', maxChars)}</tspan
              ></text
            >
          {/if}
          {#if issue}
            <g class="badge {issue}" transform="translate({w - 14},{py})">
              <circle r={5.5} />
              <text y={3.2} text-anchor="middle">!</text>
              <title>{pinIssueText(pin.id)}</title>
            </g>
          {/if}
        </g>
      {/each}
    {/each}

    <!-- pin anchor dots on both edges -->
    {#each node.connectors as conn (conn.id)}
      {#each conn.pins as pin (pin.id)}
        {const py = $derived(layout.pinY.get(pin.id) ?? 0)}
        {const fill = $derived(dotFill(pin.id))}
        {#each [0, w] as dx (dx)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <circle
            class={['dot', { editable, connected: fill !== '#0f1216', hl: ed.highlight.pins.has(pin.id) }]}
            data-pin-id={pin.id}
            cx={dx}
            cy={py}
            r={4}
            {fill}
            onpointerdown={(e) => onpindown(e, pin.id)}
            onpointerenter={() => (ed.hoverPin = pin.id)}
            onpointerleave={() => {
              if (ed.hoverPin === pin.id) ed.hoverPin = null;
            }}
          />
        {/each}
      {/each}
    {/each}
  {/if}
</g>

<style>
  .node {
    transition: opacity 0.15s;
  }
  .node.faded {
    opacity: 0.32;
  }
  .shadow {
    fill: #00000055;
  }
  .body {
    fill: #181d25;
    stroke: #343c4a;
    stroke-width: 1.2;
  }
  .through .body {
    stroke: #4fb6a8;
    stroke-width: 1.6;
    stroke-dasharray: 7 3;
  }
  .selected .body {
    stroke: var(--accent);
    stroke-width: 2;
  }
  .matched .body {
    stroke: #e5c07b;
    stroke-width: 2;
  }
  .open .body {
    fill: #12161c;
    stroke: #5d6676;
    stroke-dasharray: 5 4;
  }
  .open.selected .body {
    stroke: var(--accent);
  }
  .header {
    cursor: pointer;
  }
  .header.draggable {
    cursor: grab;
  }
  .header.draggable:active {
    cursor: grabbing;
  }
  text {
    font-family: var(--sans);
    font-size: 11px;
    fill: #c9d1dd;
    pointer-events: none;
    user-select: none;
  }
  .hname {
    font-weight: 650;
    font-size: 12.5px;
    letter-spacing: 0.01em;
  }
  .open .hname {
    font-family: var(--mono);
    font-size: 11px;
    letter-spacing: 0.1em;
  }
  .hmeta {
    font-size: 10.5px;
    opacity: 0.75;
  }
  .empty {
    fill: var(--faint);
    font-style: italic;
  }
  .ctitle {
    cursor: pointer;
  }
  .ctitle rect {
    fill: #222935;
  }
  .ctitle:hover rect {
    fill: #29313f;
  }
  .ctitle.csel rect {
    fill: #213651;
    stroke: var(--accent-2);
  }
  .ctitle.cmatch rect {
    stroke: #e5c07b;
  }
  .cname {
    font-weight: 600;
    font-size: 11px;
    fill: #dfe5ee;
  }
  .cpn {
    font-family: var(--mono);
    font-size: 10px;
    fill: #7f8a9c;
  }
  .row {
    fill: transparent;
  }
  .pin:hover .row,
  .pin.hl .row {
    fill: #6aa9ff1c;
  }
  .pin.pmatch .row {
    fill: #e5c07b22;
  }
  .pin.target .row {
    fill: #3fbf7f40;
  }
  .pin.flash .row {
    animation: rowflash 0.6s ease-in-out 4;
  }
  @keyframes rowflash {
    50% {
      fill: #ffffff40;
    }
  }
  .plabel {
    font-size: 11px;
  }
  .pnum {
    font-family: var(--mono);
    font-size: 10.5px;
    fill: #8a94a6;
  }
  .sep {
    fill: #4f5868;
  }
  .nolabel {
    fill: #5d6676;
  }
  .open .plabel {
    fill: #8a94a6;
    font-size: 10px;
  }
  .badge circle {
    fill: var(--warn);
    stroke: #0f1216;
    stroke-width: 1;
  }
  .badge.error circle {
    fill: var(--err);
  }
  .badge text {
    fill: #111;
    font-weight: 800;
    font-size: 9px;
  }
  .badge.error text {
    fill: #fff;
  }
  .badge {
    pointer-events: all;
  }
  .dot {
    stroke: #8a94a6;
    stroke-width: 1.3;
    transition: r 0.1s;
  }
  .dot.connected {
    stroke: #0b0d10;
  }
  .dot.editable {
    cursor: crosshair;
  }
  .dot.hl,
  .dot.editable:hover {
    r: 5.5;
    stroke: #fff;
  }
</style>
