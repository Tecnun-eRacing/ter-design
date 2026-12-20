<script lang="ts">
  import { copyText } from '../lib/clipboard';
  import { AI_PROMPT, parseNodeJson, summary } from '../lib/nodeJson';
  import { toast } from '../lib/session.svelte';
  import { ed } from '../lib/store.svelte';

  let { mode, onclose }: { mode: 'import' | 'prompt'; onclose: () => void } = $props();

  let text = $state('');
  let busy = $state(false);
  let serverError = $state<string | null>(null);
  let ta = $state<HTMLTextAreaElement | null>(null);

  const parsed = $derived(text.trim() ? parseNodeJson(text) : null);

  $effect(() => {
    ta?.focus();
    if (mode === 'prompt') ta?.select();
  });

  async function doImport() {
    if (!parsed?.ok || busy) return;
    busy = true;
    serverError = null;
    try {
      const c = ed.viewCenter();
      await ed.importNodesAt(parsed.nodes, { x: c.x - 110, y: c.y - 60 });
      onclose();
    } catch (e) {
      serverError = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function copyPrompt() {
    if (await copyText(AI_PROMPT)) toast('AI prompt copied');
    else toast('Clipboard not available: select the text and copy it by hand', 'error');
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') onclose();
    else if (e.key === 'Enter' && (e.ctrlKey || e.metaKey) && mode === 'import') doImport();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div class="backdrop" onclick={(e) => e.target === e.currentTarget && onclose()} onkeydown={onKey}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={mode === 'import' ? 'Import node' : 'AI prompt'}>
    {#if mode === 'import'}
      <h3>Import node from JSON</h3>
      <p class="muted">
        Paste one node, an array of nodes or <code>{'{"nodes": [...]}'}</code> (a harness export works too: its nodes are added, not its wires).
        Use <b>Copy AI prompt</b> with a picture of the connector to have an AI write it. Names already in use get a “ (2)” suffix.
      </p>
      <textarea bind:this={ta} bind:value={text} class="mono" spellcheck="false" placeholder={'{\n  "name": "BMS",\n  "connectors": [{ "name": "J1", "pin_count": 12, "pin_labels": { "1": "GND" } }]\n}'}></textarea>
      <div class="status">
        {#if serverError}
          <span class="err">{serverError}</span>
        {:else if parsed && !parsed.ok}
          <span class="err">{parsed.error}</span>
        {:else if parsed?.ok}
          <span class="ok">Ready: {summary(parsed.nodes)}</span>
        {/if}
      </div>
      <div class="actions">
        <button class="ghost" onclick={copyPrompt}>Copy AI prompt</button>
        <span class="spacer"></span>
        <button onclick={onclose}>Cancel</button>
        <button class="primary" disabled={!parsed?.ok || busy} onclick={doImport} title="Ctrl+Enter">{busy ? 'Importing…' : 'Import'}</button>
      </div>
    {:else}
      <h3>AI prompt for node JSON</h3>
      <p class="muted">The clipboard is not available here; select all and copy it by hand.</p>
      <textarea bind:this={ta} readonly class="mono" value={AI_PROMPT}></textarea>
      <div class="actions">
        <span class="spacer"></span>
        <button class="primary" onclick={onclose}>Close</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: #0009;
    display: grid;
    place-items: center;
    z-index: 50;
  }
  .dialog {
    width: min(720px, 92vw);
    max-height: 90vh;
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: var(--panel);
    border: 1px solid var(--border-2);
    border-radius: 10px;
    padding: 16px;
    box-shadow: 0 10px 40px #000a;
  }
  h3 {
    margin: 0;
    font-size: 15px;
  }
  p {
    margin: 0;
    line-height: 1.5;
  }
  textarea {
    min-height: 320px;
    resize: vertical;
    font-size: 12px;
    white-space: pre;
  }
  .status {
    min-height: 18px;
    font-size: 12px;
    word-break: break-word;
  }
  .err {
    color: var(--err);
  }
  .ok {
    color: #9fe0bf;
  }
  .actions {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .spacer {
    flex: 1;
  }
</style>
