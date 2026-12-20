<script lang="ts">
  import { api } from '../lib/api';
  import { swatchBackground } from '../lib/colors';
  import { ed } from '../lib/store.svelte';

  type Col = 'from' | 'fromLabel' | 'to' | 'toLabel' | 'color' | 'gauge' | 'label' | 'multiwire';
  const COLS: { key: Col; title: string }[] = [
    { key: 'from', title: 'From' },
    { key: 'fromLabel', title: 'From label' },
    { key: 'to', title: 'To' },
    { key: 'toLabel', title: 'To label' },
    { key: 'color', title: 'Color' },
    { key: 'gauge', title: 'Gauge' },
    { key: 'label', title: 'Label' },
    { key: 'multiwire', title: 'Multi' },
  ];

  let sortKey = $state<Col>('from');
  let asc = $state(true);
  let onlyVisible = $state(false);

  const rows = $derived.by(() => {
    const visible = new Set(ed.visibleWires.map((w) => w.id));
    const r = ed.wires
      .filter((w) => !onlyVisible || visible.has(w.id))
      .map((w) => ({
        wire: w,
        from: ed.pinName(w.from_pin, false),
        fromLabel: ed.pinIndex.get(w.from_pin)?.pin.label ?? '',
        to: ed.isOpenPin(w.to_pin) ? 'OPEN' : ed.pinName(w.to_pin, false),
        toLabel: ed.pinIndex.get(w.to_pin)?.pin.label ?? '',
        color: w.color ?? '',
        gauge: w.gauge ?? '',
        label: w.label ?? '',
        multiwire: w.multiwire ? 'yes' : '',
        issue: ed.issueWires.get(w.id) ?? null,
      }));
    const k = sortKey;
    r.sort((a, b) => {
      const c = String(a[k]).localeCompare(String(b[k]), undefined, { numeric: true, sensitivity: 'base' });
      return asc ? c : -c;
    });
    return r;
  });

  function sortBy(k: Col) {
    if (sortKey === k) asc = !asc;
    else {
      sortKey = k;
      asc = true;
    }
  }
</script>

<div class="wrap">
  <div class="bar">
    <span class="muted">{rows.length} wire{rows.length === 1 ? '' : 's'}</span>
    <label class="chk"><input type="checkbox" bind:checked={onlyVisible} /> only wires visible with current filters</label>
    <div class="spacer"></div>
    {#if ed.harnessId}
      <a class="btn small" href={api.wiresCsvUrl(ed.harnessId)} download>Download CSV</a>
    {/if}
  </div>
  <div class="scroll">
    <table>
      <thead>
        <tr>
          <th class="ic"></th>
          {#each COLS as c (c.key)}
            <th class={{ sorted: sortKey === c.key }} onclick={() => sortBy(c.key)}>
              {c.title}
              {#if sortKey === c.key}<span class="arrow">{asc ? '▲' : '▼'}</span>{/if}
            </th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each rows as r (r.wire.id)}
          <tr class={{ sel: ed.selection?.kind === 'wire' && ed.selection.id === r.wire.id }} onclick={() => ed.focusWire(r.wire.id)}>
            <td class="ic">{#if r.issue}<span class="dot {r.issue}"></span>{/if}</td>
            <td class="mono">{r.from}</td>
            <td>{r.fromLabel}</td>
            <td class={['mono', { open: r.to === 'OPEN' }]}>{r.to}</td>
            <td>{r.toLabel}</td>
            <td><span class="cc"><span class="swatch" style:background={swatchBackground(r.wire.color)}></span>{r.color}</span></td>
            <td>{r.gauge}</td>
            <td>{r.label}</td>
            <td>{r.multiwire}</td>
          </tr>
        {:else}
          <tr><td colspan="9" class="empty">No wires.</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .wrap {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
    background: var(--panel);
  }
  .chk {
    display: flex;
    gap: 6px;
    align-items: center;
    color: var(--muted);
    cursor: pointer;
  }
  .spacer {
    flex: 1;
  }
  .scroll {
    flex: 1;
    overflow: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th {
    position: sticky;
    top: 0;
    background: var(--panel-2);
    text-align: left;
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--muted);
    padding: 7px 10px;
    border-bottom: 1px solid var(--border-2);
    cursor: pointer;
    user-select: none;
    white-space: nowrap;
  }
  th.sorted {
    color: var(--text);
  }
  .arrow {
    font-size: 9px;
    margin-left: 3px;
  }
  td {
    padding: 5px 10px;
    border-bottom: 1px solid var(--border);
    white-space: nowrap;
  }
  td.mono {
    font-size: 12px;
  }
  td.open {
    color: var(--faint);
  }
  tbody tr {
    cursor: pointer;
  }
  tbody tr:hover {
    background: #1b212a;
  }
  tr.sel {
    background: #1d2c40;
  }
  .ic {
    width: 18px;
    padding-right: 0;
    cursor: default;
  }
  .dot {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--warn);
  }
  .dot.error {
    background: var(--err);
  }
  .cc {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .empty {
    text-align: center;
    color: var(--muted);
    padding: 30px;
  }
</style>
