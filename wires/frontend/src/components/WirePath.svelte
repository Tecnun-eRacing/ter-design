<script lang="ts">
  import { outlineFor, parseColor } from '../lib/colors';
  import { wireCurve, type Anchor } from '../lib/geometry';
  import type { Severity, Wire } from '../lib/types';

  let {
    wire,
    a,
    b,
    selected = false,
    highlighted = false,
    faded = false,
    issue = null,
    flash = false,
    toOpen = false,
    onselect,
    onhover,
  }: {
    wire: Wire;
    a: Anchor;
    b: Anchor;
    selected?: boolean;
    highlighted?: boolean;
    faded?: boolean;
    issue?: Severity | null;
    flash?: boolean;
    toOpen?: boolean;
    onselect?: (e: PointerEvent) => void;
    onhover?: (on: boolean) => void;
  } = $props();

  const c = $derived(parseColor(wire.color));
  const curve = $derived(wireCurve(a, b));
  const w = $derived(highlighted || selected ? 1.5 : 1);
</script>

<g class={['wire', { faded, hl: highlighted, selected }]}>
  {#if issue}
    <path class="glow" d={curve.d} stroke={issue === 'error' ? '#f0544f' : '#f0a030'} stroke-width={11} filter="url(#wire-glow)" />
  {/if}
  {#if selected}
    <path class="sel" d={curve.d} stroke="#9cc6ff" stroke-width={10 * w} />
  {/if}
  <path d={curve.d} stroke={outlineFor(c)} stroke-width={4.6 * w} />
  <path d={curve.d} stroke={c.primary} stroke-width={2.8 * w} stroke-dasharray={toOpen ? '10 4' : undefined} />
  {#if c.stripe}
    <path d={curve.d} stroke={c.stripe} stroke-width={2.8 * w} stroke-dasharray="4 8" />
  {/if}
  {#if flash}
    <path class="flash" d={curve.d} stroke="#ffffff" stroke-width={8} />
  {/if}
  {#if toOpen}
    <circle cx={b.x} cy={b.y} r={4} fill="#0f1216" stroke={c.primary} stroke-width={2} />
  {/if}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <path
    class="hit"
    d={curve.d}
    stroke-width={14}
    onpointerdown={(e) => onselect?.(e)}
    onpointerenter={() => onhover?.(true)}
    onpointerleave={() => onhover?.(false)}
  >
    <title>{wire.label ?? ''}{wire.color ? ` [${wire.color}]` : ''}{wire.gauge ? ` ${wire.gauge}` : ''}</title>
  </path>
</g>

<style>
  path {
    fill: none;
    stroke-linecap: round;
  }
  .wire {
    transition: opacity 0.15s;
  }
  .wire.faded {
    opacity: 0.12;
  }
  .glow {
    opacity: 0.55;
  }
  .sel {
    opacity: 0.35;
  }
  .hit {
    stroke: transparent;
    cursor: pointer;
    pointer-events: stroke;
  }
  .flash {
    animation: flash 0.6s ease-in-out 4;
    opacity: 0;
  }
  @keyframes flash {
    50% {
      opacity: 0.8;
    }
  }
</style>
