<script lang="ts">
  import { formatMilliseconds, type DatabaseStatus } from './database';

  interface Props {
    /** The startup status, or null in a plain browser (npm run dev). */
    status: DatabaseStatus | null;
    /** Show the details without a click (the database error screen). */
    open?: boolean;
  }

  let { status, open = false }: Props = $props();

  const titles = {
    ready: 'Database OK',
    integrityProblem: 'Database problem found',
    error: 'Database could not be opened',
  } as const;
</script>

<details class="database-status {status?.health ?? 'pending'}" {open}>
  <summary>
    {#if status}{titles[status.health]}{:else}Database status{/if}
  </summary>
  <div class="details">
    {#if status}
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
      {:else if status.audit.state === 'notChecked' && status.health !== 'error'}
        <small>
          Audit log tamper check did not run.{#if status.audit.problem}
            {status.audit.problem}{/if}
        </small>
      {/if}
    {:else}
      <span>Database status is available only in the desktop app.</span>
    {/if}
  </div>
</details>

<style>
  .database-status {
    width: 100%;
    max-width: 34rem;
    padding: 0.5rem 0.9rem;
    border-left: 4px solid #6b7280;
    background: #f3f4f6;
    color: #111827;
  }
  summary {
    cursor: pointer;
    font-weight: 600;
  }
  .details {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    margin-top: 0.4rem;
  }
  small {
    color: #374151;
  }
  code {
    word-break: break-all;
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
