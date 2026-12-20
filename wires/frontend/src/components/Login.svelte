<script lang="ts">
  import { api, ApiError } from '../lib/api';
  import { session } from '../lib/session.svelte';

  let password = $state('');
  let error = $state<string | null>(null);
  let busy = $state(false);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!password) return;
    busy = true;
    error = null;
    try {
      const r = await api.login(password);
      session.role = r.role;
    } catch (err) {
      error = err instanceof ApiError && err.status === 401 ? 'Wrong password' : err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="wrap">
  <form class="card" onsubmit={submit}>
    <div class="logo">
      <svg viewBox="0 0 48 32" width="48" height="32" aria-hidden="true">
        <path d="M6 24 C20 24 28 8 42 8" stroke="#e5a33d" stroke-width="4" fill="none" stroke-linecap="round" />
        <path d="M6 8 C20 8 28 24 42 24" stroke="#3e7bfa" stroke-width="4" fill="none" stroke-linecap="round" />
        <circle cx="6" cy="24" r="3.5" fill="#dde3ec" />
        <circle cx="42" cy="8" r="3.5" fill="#dde3ec" />
        <circle cx="6" cy="8" r="3.5" fill="#dde3ec" />
        <circle cx="42" cy="24" r="3.5" fill="#dde3ec" />
      </svg>
      <h1>Wires</h1>
    </div>
    <p class="muted">Wire harness drawing tool</p>
    <!-- svelte-ignore a11y_autofocus -->
    <input type="password" placeholder="Password" bind:value={password} autofocus autocomplete="current-password" />
    {#if error}<div class="err">{error}</div>{/if}
    <button class="primary" type="submit" disabled={busy || !password}>{busy ? 'Checking…' : 'Enter'}</button>
  </form>
</div>

<style>
  .wrap {
    height: 100vh;
    display: grid;
    place-items: center;
    background: radial-gradient(circle at 50% 30%, #1a2230 0%, var(--bg) 60%);
  }
  .card {
    width: 320px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 28px;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: 0 20px 50px #0008;
  }
  .logo {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  h1 {
    margin: 0;
    font-size: 22px;
    letter-spacing: 0.02em;
  }
  p {
    margin: -4px 0 6px;
  }
  .err {
    color: var(--err);
    font-size: 12px;
  }
  button {
    justify-content: center;
    padding: 8px;
  }
</style>
