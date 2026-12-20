// Wire color parsing: "red", "#f00", "red/black" (primary/stripe).

/** Nice-looking hex values for common wire color names. */
const NAMED: Record<string, string> = {
  black: '#1c1c1f',
  red: '#e5484d',
  blue: '#3e7bfa',
  green: '#30a46c',
  yellow: '#f5d90a',
  white: '#f2f2f2',
  orange: '#f76b15',
  brown: '#8d5b3b',
  grey: '#8b8d98',
  gray: '#8b8d98',
  violet: '#8e4ec6',
  purple: '#8e4ec6',
  pink: '#e93d82',
  tan: '#c9a77c',
  cyan: '#05a2c2',
};

export const NO_COLOR = '#7c8594';

export const SOLID_PRESETS = ['black', 'red', 'blue', 'green', 'yellow', 'white', 'orange', 'brown', 'grey', 'violet', 'pink'];
export const STRIPE_PRESETS = [
  'red/black',
  'red/white',
  'black/white',
  'white/black',
  'blue/white',
  'green/yellow',
  'yellow/black',
  'white/red',
  'brown/white',
  'orange/black',
  'violet/white',
  'grey/black',
];

export interface WireColor {
  primary: string; // resolved css color (hex when known)
  stripe: string | null;
  primaryHex: string | null;
}

const hexCache = new Map<string, string | null>();
let ctx: CanvasRenderingContext2D | null = null;

/** Normalise any css color to #rrggbb using a canvas; null if unknown/not available. */
export function toHex(c: string): string | null {
  const key = c.trim().toLowerCase();
  if (!key) return null;
  if (NAMED[key]) return NAMED[key];
  if (hexCache.has(key)) return hexCache.get(key)!;
  let out: string | null = null;
  if (/^#([0-9a-f]{3}|[0-9a-f]{6})$/.test(key)) {
    out = key.length === 4 ? '#' + key[1] + key[1] + key[2] + key[2] + key[3] + key[3] : key;
  } else if (typeof document !== 'undefined') {
    if (!ctx) ctx = document.createElement('canvas').getContext('2d');
    if (ctx) {
      ctx.fillStyle = '#010203';
      ctx.fillStyle = key;
      const v = String(ctx.fillStyle);
      if (v !== '#010203' && v.startsWith('#')) out = v;
      else if (v.startsWith('rgb')) {
        const m = v.match(/\d+/g);
        if (m) out = '#' + m.slice(0, 3).map((n) => Number(n).toString(16).padStart(2, '0')).join('');
      }
    }
  }
  hexCache.set(key, out);
  return out;
}

function resolve(c: string): string {
  return toHex(c) ?? c.trim();
}

export function parseColor(color: string | null | undefined): WireColor {
  if (!color || !color.trim()) return { primary: NO_COLOR, stripe: null, primaryHex: NO_COLOR };
  const [p, s] = color.split('/', 2).map((x) => x.trim());
  const primaryHex = toHex(p);
  return {
    primary: primaryHex ?? resolve(p),
    stripe: s ? resolve(s) : null,
    primaryHex,
  };
}

/** Relative luminance 0..1 of a hex color. */
export function luminance(hex: string): number {
  const h = hex.replace('#', '');
  if (h.length !== 6) return 0.5;
  const ch = [0, 2, 4].map((i) => {
    const v = parseInt(h.slice(i, i + 2), 16) / 255;
    return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * ch[0] + 0.7152 * ch[1] + 0.0722 * ch[2];
}

/** Black or white text, whichever reads better on the given background. */
export function contrastText(bg: string | null | undefined): string {
  const hex = bg ? toHex(bg) : null;
  if (!hex) return '#f2f4f8';
  return luminance(hex) > 0.36 ? '#111318' : '#f7f8fa';
}

/** Outline under a wire: dark for light wires, lighter grey for very dark wires (visible on dark canvas). */
export function outlineFor(c: WireColor): string {
  const hex = c.primaryHex;
  if (hex && luminance(hex) < 0.04) return '#5b6474';
  return '#0a0c10';
}

/** Key used for color filters: normalised text, "" for no color. */
export function colorKey(color: string | null | undefined): string {
  return (color ?? '').trim().toLowerCase();
}

/** CSS background for a swatch (solid or striped). */
export function swatchBackground(color: string | null | undefined): string {
  const c = parseColor(color);
  if (!c.stripe) return c.primary;
  return `repeating-linear-gradient(135deg, ${c.primary} 0 6px, ${c.stripe} 6px 9px)`;
}
