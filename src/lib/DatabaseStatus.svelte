<script lang="ts">
  import { onMount } from 'svelte';
  import { formatMilliseconds, getDatabaseStatus, type DatabaseStatus } from './database';

  let status = $state<DatabaseStatus | null>(null);
  let unavailable = $state(false);

  const titles = {
    ready: 'Database OK',
    integrityProblem: 'Database problem found',
    error: 'Database could not be opened',
  } as const;

  onMount(async () => {
    try {
      status = await getDatabaseStatus();
    } catch {
      // Running in a plain browser (npm run dev) instead of the desktop app.
      unavailable = true;
    }
  });
</script>

<div class="database-status {status?.health ?? 'pending'}" role="status" aria-live="polite">
  {#if status}
    {#if status.devProfile}
      <p class="dev-profile">
        Development profile <code>{status.devProfile}</code>: a disposable test database and key.
        Your real development database and key are not used.
      </p>
    {/if}
    <strong>{titles[status.health]}</strong>
    <span>{status.message}</span>
    {#if status.health !== 'error'}
      <small>
        Opened in {formatMilliseconds(status.openMicroseconds)}; integrity check took
        {formatMilliseconds(status.checkMicroseconds)}{#if status.problemCount > 0}; {status.problemCount}
          problem(s) found{/if}.{#if status.schemaVersion !== null}
          Schema version {status.schemaVersion}{#if status.upgradedFrom !== null}
            (upgraded from {status.upgradedFrom}){/if}.{/if}
      </small>
      {#if status.safetyCopy}
        <small>Safety copy saved before the upgrade: <code>{status.safetyCopy}</code></small>
      {/if}
    {/if}
    {#if status.audit.state === 'intact'}
      <small>
        Audit log tamper check passed: {status.audit.entries} entries checked in
        {formatMilliseconds(status.audit.checkMicroseconds)}.
      </small>
    {:else if status.audit.state === 'broken'}
      <p class="audit-warning" role="alert">
        <strong>Audit log warning.</strong>
        {status.audit.problem}
      </p>
    {:else if status.health !== 'error'}
      <small>
        Audit log tamper check did not run.{#if status.audit.problem}
          {status.audit.problem}{/if}
      </small>
    {/if}
    {#if status.roleMatrixProblem}
      <p class="audit-warning" role="alert">
        <strong>Role permissions warning.</strong>
        {status.roleMatrixProblem}
      </p>
    {/if}
  {:else if unavailable}
    <span>Database status is available only in the desktop app.</span>
  {:else}
    <span>Opening the database…</span>
  {/if}
</div>

<style>
  .database-status {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 0.75rem;
    align-items: baseline;
    margin: 0 auto;
    padding: 0.75rem 1rem;
    border-left: 4px solid #6b7280;
    background: #f3f4f6;
    color: #111827;
    text-align: left;
  }
  .database-status small {
    flex-basis: 100%;
    color: #374151;
  }
  .database-status code {
    word-break: break-all;
  }
  .dev-profile {
    flex-basis: 100%;
    margin: 0 0 0.25rem;
    padding: 0.25rem 0.75rem;
    border-left: 4px solid #1d4ed8;
    background: #eff6ff;
    color: #1e3a8a;
  }
  .audit-warning {
    flex-basis: 100%;
    margin: 0.25rem 0 0;
    padding: 0.5rem 0.75rem;
    border-left: 4px solid #b45309;
    background: #fffbeb;
    color: #78350f;
  }
  .ready {
    border-left-color: #15803d;
    background: #f0fdf4;
  }
  .integrityProblem {
    border-left-color: #b45309;
    background: #fffbeb;
  }
  .error {
    border-left-color: #b91c1c;
    background: #fef2f2;
  }
</style>
