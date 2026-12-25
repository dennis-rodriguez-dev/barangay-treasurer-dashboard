<script lang="ts">
  /**
   * The list of official receipts (M2-03), with recording, cancelling and correcting (M2-04).
   * Nothing is ever edited or deleted: a cancelled or replaced entry stays in the list.
   */
  import { untrack } from 'svelte';
  import {
    cancelReceipt,
    cancelUnusedReceipt,
    getReceiptForm,
    listReceipts,
    type ReceiptFormInfo,
    type ReceiptInfo,
    type ReceiptsInfo,
  } from '../../api/commands';
  import Button from '../../components/Button.svelte';
  import DataTable from '../../components/DataTable.svelte';
  import DateField from '../../components/DateField.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import TextField from '../../components/TextField.svelte';
  import { notifyDataChanged } from '../../dashboard/refresh.svelte';
  import { messageOf, session } from '../../session.svelte';
  import ReceiptForm from './ReceiptForm.svelte';

  const NO_FILTER = { query: '', from: '', to: '' };

  let info = $state<ReceiptsInfo | null>(null);
  let loadError = $state('');
  let error = $state('');
  let notice = $state('');
  let busy = $state(false);

  let query = $state('');
  let from = $state('');
  let to = $state('');
  /** The filter in use, so paging keeps it even while the fields are being edited. */
  let shown = NO_FILTER;

  /** The open form, or null while the list is shown. */
  let form = $state<ReceiptFormInfo | null>(null);
  let correcting = $state<ReceiptInfo | null>(null);

  let detail = $state<ReceiptInfo | null>(null);
  let cancelling = $state<ReceiptInfo | null>(null);
  let reason = $state('');
  let dialogError = $state('');

  let unusedForm = $state<ReceiptFormInfo | null>(null);
  let unusedBooklet = $state(0);
  let unusedNumber = $state('');
  let unusedDate = $state('');
  let allowSkipped = $state(false);

  const columns = [
    { key: 'number' as const, label: 'Number' },
    { key: 'date' as const, label: 'Date' },
    { key: 'payor' as const, label: 'Payor', wrap: true },
    { key: 'payment' as const, label: 'Paid by', wrap: true },
    { key: 'total' as const, label: 'Total', align: 'end' as const },
    { key: 'status' as const, label: 'Status' },
  ];

  const rows = $derived(
    (info?.receipts ?? []).map((receipt) => ({
      id: String(receipt.id),
      number: receipt.number,
      date: receipt.date,
      payor: receipt.payor || '—',
      payment: receipt.payment || '—',
      total: receipt.total,
      status: receipt.status,
    })),
  );

  /** Runs one command at a time; `show` gets a refusal's message. */
  async function run(action: () => Promise<void>, show: (message: string) => void) {
    if (busy) return;
    busy = true;
    show('');
    try {
      await action();
    } catch (failure) {
      if (!session.handle(failure)) show(messageOf(failure));
    } finally {
      busy = false;
    }
  }

  async function load(page: number, filter = shown) {
    info = await listReceipts({ ...filter, page });
    shown = filter;
  }

  function show(page: number, filter = shown) {
    return run(
      () => load(page, filter),
      (message) => {
        if (info) error = message;
        else loadError = message;
      },
    );
  }

  /** After a change was saved: a failure here is shown on the page, not in the closed dialog. */
  async function reload() {
    error = '';
    try {
      await load(info?.page ?? 1);
    } catch (failure) {
      if (!session.handle(failure)) error = messageOf(failure);
    }
  }

  $effect(() => {
    untrack(() => void show(1));
  });

  function search(event: SubmitEvent) {
    event.preventDefault();
    void show(1, { query, from, to });
  }

  function clear() {
    query = '';
    from = '';
    to = '';
    void show(1, NO_FILTER);
  }

  function openForm(receipt: ReceiptInfo | null) {
    notice = '';
    void run(
      async () => {
        const options = await getReceiptForm();
        correcting = receipt;
        detail = null;
        form = options;
      },
      (message) => (error = message),
    );
  }

  function closeForm(message = '') {
    form = null;
    correcting = null;
    notice = message;
    void show(1);
  }

  function askCancel(receipt: ReceiptInfo) {
    detail = null;
    reason = '';
    dialogError = '';
    cancelling = receipt;
  }

  function cancel(event: SubmitEvent) {
    event.preventDefault();
    const receipt = cancelling;
    if (!receipt) return;
    void run(
      async () => {
        await cancelReceipt({ id: receipt.id, reason });
        cancelling = null;
        notice = `Receipt ${receipt.number} was cancelled.`;
        notifyDataChanged();
        await reload();
      },
      (message) => (dialogError = message),
    );
  }

  function askUnused() {
    notice = '';
    void run(
      async () => {
        const options = await getReceiptForm();
        if (options.notReady) {
          error = options.notReady;
          return;
        }
        unusedBooklet = options.booklets[0]?.id ?? 0;
        unusedNumber = options.booklets[0]?.next ?? '';
        unusedDate = options.today;
        allowSkipped = false;
        reason = '';
        dialogError = '';
        unusedForm = options;
      },
      (message) => (error = message),
    );
  }

  function unusedBookletChanged() {
    unusedNumber = unusedForm?.booklets.find((item) => item.id === unusedBooklet)?.next ?? '';
  }

  function cancelUnused(event: SubmitEvent) {
    event.preventDefault();
    void run(
      async () => {
        await cancelUnusedReceipt({
          bookletId: unusedBooklet,
          number: unusedNumber,
          date: unusedDate,
          reason,
          allowSkipped,
        });
        unusedForm = null;
        notice = `Receipt ${unusedNumber} was recorded as cancelled.`;
        notifyDataChanged();
        await reload();
      },
      (message) => (dialogError = message),
    );
  }
</script>

{#if form}
  <ReceiptForm {form} {correcting} oncorrected={closeForm} onback={() => closeForm()} />
{:else if loadError}
  <p class="message error" role="alert">{loadError}</p>
{:else if !info}
  <p role="status">Loading the receipts…</p>
{:else}
  {#if notice}<p class="message info" role="status">{notice}</p>{/if}
  <div class="toolbar">
    <Button disabled={busy} onclick={() => openForm(null)}>Record receipt</Button>
    <Button variant="secondary" disabled={busy} onclick={askUnused}>Cancel an unused form</Button>
  </div>
  <form class="filter" onsubmit={search} novalidate>
    <TextField label="Number or payor" bind:value={query} maxlength={100} />
    <DateField label="From" bind:value={from} />
    <DateField label="To" bind:value={to} />
    <div class="filter-actions">
      <Button type="submit" variant="secondary" disabled={busy}>Search</Button>
      <Button variant="secondary" disabled={busy} onclick={clear}>Show all</Button>
    </div>
  </form>
  {#if error}<p class="message error" role="alert">{error}</p>{/if}
  <DataTable
    caption="Official receipts"
    {columns}
    {rows}
    rowKey="id"
    empty="No receipts to show."
    maxHeight="24rem"
  >
    {#snippet actions(row)}
      {@const receipt = info?.receipts.find((item) => String(item.id) === row.id)}
      {#if receipt}
        <Button variant="link" onclick={() => (detail = receipt)}>
          Details<span class="visually-hidden"> of {receipt.number}, {receipt.status}</span>
        </Button>
      {/if}
    {/snippet}
  </DataTable>
  <nav class="pager" aria-label="Receipt pages">
    <Button
      variant="secondary"
      disabled={busy || info.page <= 1}
      onclick={() => show(info!.page - 1)}
    >
      Newer
    </Button>
    <span role="status">Page {info.page} of {info.pages} ({info.total} receipts)</span>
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
  title={`Receipt ${detail?.number ?? ''}: ${detail?.status ?? ''}`}
>
  {#if detail}
    <p>
      {detail.date}{#if detail.payor}
        · {detail.payor}{/if}{#if detail.payment}
        · {detail.payment}{/if}
    </p>
    {#if detail.reason}<p class="message warning">Reason: {detail.reason}</p>{/if}
    {#if detail.rcd}
      <p class="message info">
        Reported in RCD {detail.rcd}. To change this receipt, cancel that RCD first.
      </p>
    {/if}
    {#if detail.lines.length > 0}
      <DataTable
        caption={detail.status === 'Posted'
          ? 'Collected for'
          : 'As first recorded (no longer counted)'}
        columns={[
          { key: 'account', label: 'Account', wrap: true },
          { key: 'fund', label: 'Fund' },
          { key: 'amount', label: 'Amount', align: 'end' },
        ]}
        rows={detail.lines.map((line, index) => ({ id: String(index), ...line }))}
        rowKey="id"
        maxHeight="14rem"
      />
    {/if}
    <p class="total">Total: <strong>{detail.total}</strong></p>
  {/if}
  {#snippet actions()}
    {#if detail?.canChange}
      <Button variant="secondary" disabled={busy} onclick={() => openForm(detail)}>
        Correct a typing mistake
      </Button>
      <Button variant="secondary" onclick={() => detail && askCancel(detail)}>
        Cancel receipt
      </Button>
    {/if}
    <Button onclick={() => (detail = null)} autofocus>Close</Button>
  {/snippet}
</Dialog>

<Dialog
  bind:open={() => cancelling !== null, (open) => !open && (cancelling = null)}
  title={`Cancel receipt ${cancelling?.number ?? ''}?`}
  {busy}
>
  <form onsubmit={cancel} novalidate>
    <p>
      It will count as zero and its number can't be used again. This can't be undone. Keep the paper
      copies in the booklet.
    </p>
    <TextField label="Reason" bind:value={reason} maxlength={200} autofocus />
    {#if dialogError}<p class="message error" role="alert">{dialogError}</p>{/if}
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={() => (cancelling = null)}>
        Go back
      </Button>
      <Button type="submit" {busy} busyLabel="Cancelling…">Cancel receipt</Button>
    </div>
  </form>
</Dialog>

<Dialog
  bind:open={() => unusedForm !== null, (open) => !open && (unusedForm = null)}
  title="Cancel an unused form"
  {busy}
>
  {#if unusedForm}
    <form onsubmit={cancelUnused} novalidate>
      <p>
        For a spoiled or lost form that nothing was collected with. Its number can't be used again,
        and this can't be undone.
      </p>
      <SelectField
        label="Booklet"
        bind:value={unusedBooklet}
        options={unusedForm.booklets}
        onchange={unusedBookletChanged}
      />
      <div class="pair">
        <TextField
          label="Receipt number"
          bind:value={unusedNumber}
          inputmode="numeric"
          maxlength={9}
          autofocus
        />
        <DateField label="Date" bind:value={unusedDate} max={unusedForm.today} />
      </div>
      <TextField label="Reason" bind:value={reason} maxlength={200} />
      <label class="check">
        <input type="checkbox" bind:checked={allowSkipped} />
        Earlier numbers are not recorded yet; I will record them later
      </label>
      {#if dialogError}<p class="message error" role="alert">{dialogError}</p>{/if}
      <div class="form-actions dialog-actions">
        <Button variant="secondary" disabled={busy} onclick={() => (unusedForm = null)}>
          Go back
        </Button>
        <Button type="submit" {busy} busyLabel="Cancelling…">Cancel this form</Button>
      </div>
    </form>
  {/if}
</Dialog>

<style>
  .toolbar,
  .filter,
  .pager {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    margin-bottom: 0.75rem;
  }
  .filter {
    align-items: end;
  }
  .filter :global(.field) {
    margin-bottom: 0;
  }
  .filter-actions {
    display: flex;
    gap: 0.5rem;
  }
  .pager {
    align-items: center;
    margin: 0.75rem 0 0;
  }
  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0 1rem;
  }
  .total {
    margin: 0.75rem 0 0;
    text-align: right;
  }
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: baseline;
    margin-bottom: 0.9rem;
  }
  .dialog-actions {
    justify-content: flex-end;
  }
</style>
