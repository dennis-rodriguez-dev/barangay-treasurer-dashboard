<script lang="ts">
  /**
   * The audit log viewer (Administrator and Treasurer, M1-13, decision 0004). Read-only: it only
   * calls `list_audit_log`, which writes nothing. Rust filters by Philippine date, pages the
   * entries and formats every value; this page decides nothing.
   */
  import { untrack } from 'svelte';
  import { listAuditLog, type AuditEntryInfo, type AuditLogInfo } from '../api/commands';
  import Button from '../components/Button.svelte';
  import DataTable from '../components/DataTable.svelte';
  import DateField from '../components/DateField.svelte';
  import Dialog from '../components/Dialog.svelte';
  import { messageOf, session } from '../session.svelte';

  let info = $state<AuditLogInfo | null>(null);
  let loadError = $state('');
  let filterError = $state('');
  let busy = $state(false);
  let from = $state('');
  let to = $state('');
  /** The filter in use, so paging keeps it even while the fields are being edited. */
  let shown = { from: '', to: '' };
  let detail = $state<AuditEntryInfo | null>(null);

  const columns = [
    { key: 'when' as const, label: 'When (PH time)', wrap: true },
    { key: 'user' as const, label: 'User', wrap: true },
    { key: 'action' as const, label: 'Action', wrap: true },
    { key: 'record' as const, label: 'Record', wrap: true },
  ];

  const rows = $derived(
    (info?.entries ?? []).map((entry) => ({
      id: String(entry.id),
      when: entry.when,
      user: entry.user,
      action: entry.action,
      record: entry.record,
    })),
  );

  async function show(page: number, filter = shown) {
    if (busy) return;
    busy = true;
    filterError = '';
    try {
      info = await listAuditLog({ from: filter.from, to: filter.to, page });
      shown = filter;
    } catch (failure) {
      if (!session.handle(failure)) {
        if (info) filterError = messageOf(failure);
        else loadError = messageOf(failure);
      }
    } finally {
      busy = false;
    }
  }

  $effect(() => {
    untrack(() => void show(1));
  });

  function filter(event: SubmitEvent) {
    event.preventDefault();
    void show(1, { from, to });
  }

  function clear() {
    from = '';
    to = '';
    void show(1, { from: '', to: '' });
  }
</script>

<h1 id="page-title" tabindex="-1">Audit log</h1>
{#if loadError}
  <p class="message error" role="alert">{loadError}</p>
{:else if !info}
  <p role="status">Loading the audit log…</p>
{:else}
  <p class="intro">Every change, newest first. The audit log is read-only.</p>
  <p class="message {info.chainIntact ? 'info' : 'error'}" role="status">{info.chainStatus}</p>
  <form class="filter" onsubmit={filter} novalidate>
    <DateField label="From" bind:value={from} />
    <DateField label="To" bind:value={to} />
    <div class="filter-actions">
      <Button type="submit" {busy} busyLabel="Loading…">Show</Button>
      <Button variant="secondary" disabled={busy} onclick={clear}>All dates</Button>
    </div>
  </form>
  {#if filterError}<p class="message error" role="alert">{filterError}</p>{/if}
  <DataTable
    caption="Audit entries"
    {columns}
    {rows}
    rowKey="id"
    empty="No entries for these dates."
    maxHeight="24rem"
  >
    {#snippet actions(row)}
      {@const entry = info?.entries.find((item) => String(item.id) === row.id)}
      {#if entry}
        <Button variant="link" onclick={() => (detail = entry)}>
          Details<span class="visually-hidden"> of entry {entry.id}</span>
        </Button>
      {/if}
    {/snippet}
  </DataTable>
  <nav class="pager" aria-label="Audit log pages">
    <Button
      variant="secondary"
      disabled={busy || info.page <= 1}
      onclick={() => show(info!.page - 1)}
    >
      Newer
    </Button>
    <span role="status">Page {info.page} of {info.pages} ({info.total} entries)</span>
    <Button
      variant="secondary"
      disabled={busy || info.page >= info.pages}
      onclick={() => show(info!.page + 1)}
    >
      Older
    </Button>
  </nav>
{/if}

<Dialog
  bind:open={() => detail !== null, (open) => !open && (detail = null)}
  title={`Entry ${detail?.id ?? ''}: ${detail?.action ?? ''}`}
>
  {#if detail}
    <p>{detail.when} · {detail.user} · {detail.record}</p>
    {#if detail.fields.length === 0}
      <p class="intro">No values were recorded for this entry.</p>
    {:else}
      <DataTable
        caption="Values before and after"
        columns={[
          { key: 'name', label: 'Field', wrap: true },
          { key: 'before', label: 'Before', wrap: true },
          { key: 'after', label: 'After', wrap: true },
        ]}
        rows={detail.fields.map((field) => ({ ...field }))}
        rowKey="name"
        maxHeight="18rem"
      />
    {/if}
  {/if}
  <div class="form-actions dialog-actions">
    <Button onclick={() => (detail = null)} autofocus>Close</Button>
  </div>
</Dialog>

<style>
  .intro {
    color: var(--text-muted);
  }
  .filter {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: end;
    margin-bottom: 0.75rem;
  }
  .filter :global(.field) {
    margin-bottom: 0;
  }
  .filter-actions {
    display: flex;
    gap: 0.5rem;
  }
  .pager {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    align-items: center;
    margin-top: 0.75rem;
  }
  .dialog-actions {
    justify-content: flex-end;
  }
</style>
