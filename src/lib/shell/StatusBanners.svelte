<script lang="ts">
  import type { DatabaseStatus } from '../database';

  interface Props {
    status: DatabaseStatus | null;
    /** The signed-in session is read-only (the audit log failed its tamper check). */
    readOnly?: boolean;
  }

  let { status, readOnly = false }: Props = $props();
</script>

{#if status?.devProfile}
  <p class="banner dev-profile">
    Development profile <code>{status.devProfile}</code>: a disposable test database and key. Your
    real development database and key are not used.
  </p>
{/if}
{#if status?.health === 'integrityProblem'}
  <p class="banner warning" role="alert">
    <strong>Database problem found.</strong>
    {status.message}
  </p>
{/if}
{#if status?.audit.state === 'broken'}
  <p class="banner warning" role="alert">
    <strong>Audit log warning.</strong>
    {status.audit.problem}
  </p>
{/if}
{#if readOnly}
  <p class="banner warning" role="status">
    <strong>Read-only.</strong> You can look at records, but nothing can be changed until the audit log
    problem is resolved.
  </p>
{/if}
{#if status?.roleMatrixProblem}
  <p class="banner warning" role="alert">
    <strong>Role permissions warning.</strong>
    {status.roleMatrixProblem}
  </p>
{/if}

<style>
  .banner {
    margin: 0;
    padding: 0.4rem 1rem;
    border-left: 4px solid;
    font-size: 0.9rem;
  }
  .dev-profile {
    border-color: #1d4ed8;
    background: var(--info-bg);
    color: var(--info);
  }
  .warning {
    border-color: #b45309;
    background: var(--warning-bg);
    color: var(--warning);
  }
</style>
