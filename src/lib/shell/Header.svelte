<script lang="ts">
  import Button from '../components/Button.svelte';
  import { router } from '../router.svelte';
  import { session } from '../session.svelte';

  let busy = $state<'lock' | 'logout' | null>(null);
  let error = $state('');

  async function run(action: 'lock' | 'logout') {
    busy = action;
    error = '';
    try {
      await (action === 'lock' ? session.lock() : session.logout());
    } catch {
      error = 'That did not work. Try again.';
    } finally {
      busy = null;
    }
  }
</script>

<header class="header">
  <div class="barangay">
    {#if session.info?.barangayName}
      <strong>{session.info.barangayName}</strong>
    {:else}
      <span class="muted">Barangay profile not set up</span>
    {/if}
  </div>
  <div class="user">
    <span class="who">
      <strong>{session.info?.user.fullName}</strong>
      <span class="muted">{session.info?.user.roleName}</span>
    </span>
    {#if error}<span class="error" role="alert">{error}</span>{/if}
    <Button variant="link" onclick={() => router.go('change-password')}>Change password</Button>
    <Button
      variant="secondary"
      busy={busy === 'logout'}
      busyLabel="Logging out…"
      onclick={() => run('logout')}
    >
      Log out
    </Button>
    <Button busy={busy === 'lock'} busyLabel="Locking…" onclick={() => run('lock')}>Lock</Button>
  </div>
</header>

<style>
  .header {
    display: flex;
    gap: 1rem;
    align-items: center;
    justify-content: space-between;
    min-height: 3.5rem;
    padding: 0.5rem 1.25rem;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
  }
  .barangay {
    overflow: hidden;
    font-size: 1.05rem;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .user {
    display: flex;
    flex-shrink: 0;
    gap: 0.75rem;
    align-items: center;
  }
  .who {
    display: flex;
    flex-direction: column;
    line-height: 1.2;
    text-align: right;
  }
  .muted {
    color: var(--text-muted);
    font-size: 0.85rem;
  }
  .error {
    color: var(--danger);
  }
</style>
