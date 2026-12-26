<script lang="ts">
  import { session } from '../session.svelte';

  /** The welcome card: who is signed in, for which barangay, today's date and the last backup. */
  interface Props {
    /** Today's date in words, from Rust (Philippine time), or null while it loads. */
    todayLabel: string | null;
    /** The last backup in words, from Rust, or null for a user who cannot make one. */
    lastBackup: string | null;
  }

  let { todayLabel, lastBackup }: Props = $props();
  const user = $derived(session.info?.user);
  const barangay = $derived(session.info?.barangayName ?? null);
</script>

<section class="welcome" aria-labelledby="welcome-title">
  <h2 id="welcome-title">Welcome, {user?.fullName}</h2>
  <dl>
    <dt>Role</dt>
    <dd>{user?.roleName}</dd>
    <dt>Barangay</dt>
    <dd>
      {#if barangay}{barangay}{:else}<span class="muted">Barangay profile not set up</span>{/if}
    </dd>
    <dt>Today</dt>
    <dd>{todayLabel ?? '…'}</dd>
    {#if lastBackup}
      <dt>Last backup</dt>
      <dd>{lastBackup}</dd>
    {/if}
  </dl>
</section>

<style>
  .muted {
    color: var(--text-muted);
  }
  .welcome {
    padding: 1rem 1.25rem;
    background: var(--surface);
    border: 1px solid var(--border);
    border-left: 4px solid var(--accent);
    border-radius: var(--radius);
    margin-bottom: 1.25rem;
  }
  h2 {
    font-size: 1.15rem;
  }
  dl {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: 0.25rem 1rem;
    margin: 0;
  }
  dt {
    color: var(--text-muted);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
</style>
