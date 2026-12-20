// Clipboard writes + node copy/duplicate actions shared by the toolbar, inspector and shortcuts.
import { nodesToClipboard, nodeToJson } from './nodeJson';
import { toast, toastError } from './session.svelte';
import { ed } from './store.svelte';
import type { Node } from './types';

/** Copy text; falls back to execCommand when the async clipboard API is unavailable (plain http). */
export async function copyText(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard && window.isSecureContext) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    /* fall through */
  }
  const ta = document.createElement('textarea');
  ta.value = text;
  ta.setAttribute('readonly', '');
  ta.style.position = 'fixed';
  ta.style.opacity = '0';
  document.body.appendChild(ta);
  ta.select();
  let ok = false;
  try {
    ok = document.execCommand('copy');
  } catch {
    ok = false;
  }
  ta.remove();
  return ok;
}

export async function copyNodes(nodes: Node[]) {
  if (!nodes.length) return;
  if (await copyText(nodesToClipboard(nodes))) {
    toast(`Copied ${nodes.length} node${nodes.length === 1 ? '' : 's'} as JSON — paste with Ctrl+V (any harness)`);
  } else {
    toast('Could not access the clipboard', 'error');
  }
}

/** Duplicate nodes (connectors + pin labels, no wires) 40 px down-right. */
export async function duplicateNodes(nodes: Node[]) {
  if (!nodes.length) return;
  const x = Math.min(...nodes.map((n) => n.x)) + 40;
  const y = Math.min(...nodes.map((n) => n.y)) + 40;
  try {
    await ed.importNodesAt(nodes.map(nodeToJson), { x, y });
  } catch (e) {
    toastError(e);
  }
}
