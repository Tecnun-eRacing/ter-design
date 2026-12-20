<script lang="ts">
  import { dismissToast, toasts } from '../lib/session.svelte';
</script>

<div class="toasts">
  {#each toasts.list as t (t.id)}
    <button class="toast {t.kind}" onclick={() => dismissToast(t.id)} title="Dismiss">
      <span class="icon">{t.kind === 'error' ? '!' : 'i'}</span>
      <span class="text">{t.text}</span>
    </button>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    right: 16px;
    bottom: 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    z-index: 1000;
    max-width: 420px;
  }
  .toast {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    text-align: left;
    white-space: normal;
    padding: 10px 14px;
    background: #1d232d;
    border: 1px solid var(--border-2);
    box-shadow: 0 8px 24px #0009;
    animation: slide 0.18s ease-out;
  }
  .toast.error {
    border-color: #7a3333;
    background: #2a1b1d;
  }
  .text {
    white-space: pre-wrap;
    max-height: 50vh;
    overflow: auto;
    font-size: 12px;
  }
  .icon {
    flex: none;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font-weight: 700;
    font-size: 11px;
    background: var(--accent-2);
    color: #fff;
  }
  .error .icon {
    background: var(--err);
  }
  @keyframes slide {
    from {
      transform: translateY(8px);
      opacity: 0;
    }
  }
</style>
