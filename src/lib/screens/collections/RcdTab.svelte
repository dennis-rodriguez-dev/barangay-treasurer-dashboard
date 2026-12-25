<script lang="ts">
  /**
   * The Report of Collections and Deposits (M2-05, decision 0016). The Treasurer chooses only a
   * date; Rust picks the receipts, adds them up and says what blocks posting. A posted RCD is
   * never edited or deleted, and only the newest one can be cancelled, if it is not deposited.
   */
  import { tick, untrack } from 'svelte';
  import {
    cancelRcd,
    getRcd,
    getRcdForm,
    listRcds,
    postRcd,
    previewRcd,
    type RcdDetailInfo,
    type RcdFormInfo,
    type RcdPreviewInfo,
    type RcdsInfo,
  } from '../../api/commands';
  import Button from '../../components/Button.svelte';
  import ConfirmPost from '../../components/ConfirmPost.svelte';
  import DataTable from '../../components/DataTable.svelte';
  import DateField from '../../components/DateField.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import TextField from '../../components/TextField.svelte';
  import { notifyDataChanged } from '../../dashboard/refresh.svelte';
  import { messageOf, session } from '../../session.svelte';
  import RcdPrintout from './RcdPrintout.svelte';
  import RcdReport from './RcdReport.svelte';

  let form = $state<RcdFormInfo | null>(null);
  let info = $state<RcdsInfo | null>(null);
  let to = $state('');
  let error = $state('');
  let notice = $state('');
  let busy = $state(false);

  /** The RCD being prepared, and the date it was worked out for. */
  let preview = $state<RcdPreviewInfo | null>(null);
  let previewTo = '';
  let confirming = $state(false);
  let postError = $state('');

  /** A posted or cancelled RCD being read. */
  let detail = $state<RcdDetailInfo | null>(null);
  let cancelling = $state(false);
  let reason = $state('');
  let cancelError = $state('');

  let heading = $state<HTMLHeadingElement>();
  let lastHeading: HTMLHeadingElement | undefined;

  const rows = $derived(
    (info?.rcds ?? []).map((rcd) => ({
      id: String(rcd.id),
      number: rcd.number,
      dates: `${rcd.from} to ${rcd.to}`,
      receipts: rcd.receipts,
      total: rcd.total,
      status: rcd.status,
    })),
  );

  const summary = $derived(
    preview
      ? [
          { label: 'Period', value: preview.report.period },
          { label: 'Receipts', value: String(preview.report.receipts.length) },
          { label: 'Cash', value: preview.report.cash },
          { label: 'Checks', value: preview.report.check },
          { label: 'Total collections', value: preview.report.total },
          { label: 'Treasurer', value: preview.report.treasurerName },
        ]
      : [],
  );

  /** Runs one command at a time; `show` gets a refusal's message. */
  async function run(
    action: () => Promise<void>,
    show: (message: string) => void = (message) => (error = message),
  ) {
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

  async function load(page: number) {
    const [nextForm, nextInfo] = await Promise.all([getRcdForm(), listRcds({ page })]);
    form = nextForm;
    info = nextInfo;
    to = nextForm.latest;
  }

  $effect(() => {
    untrack(() => void run(() => load(1)));
  });

  /** A screen without a first field gives its heading the focus, once any dialog has closed. */
  $effect(() => {
    if (heading && heading !== lastHeading && !confirming) {
      heading.focus();
      lastHeading = heading;
    }
  });

  function prepare(event: SubmitEvent) {
    event.preventDefault();
    notice = '';
    void run(async () => {
      const chosen = to;
      preview = await previewRcd({ to: chosen });
      previewTo = chosen;
    });
  }

  async function post() {
    postError = '';
    try {
      detail = await postRcd({ to: previewTo });
    } catch (failure) {
      if (!session.handle(failure)) postError = messageOf(failure);
      throw failure;
    }
    preview = null;
    notice = `RCD ${detail.rcd.number} was posted.`;
    notifyDataChanged();
  }

  function open(id: string) {
    notice = '';
    void run(async () => {
      detail = await getRcd({ id: Number(id) });
    });
  }

  /** Reads the RCD again first, so the print date and the deposits are current. */
  function print() {
    const id = detail?.rcd.id;
    if (id === undefined) return;
    void run(async () => {
      detail = await getRcd({ id });
      await tick();
      window.print();
    });
  }

  function backToList(message = '') {
    preview = null;
    detail = null;
    notice = message;
    void run(() => load(info?.page ?? 1));
  }

  function askCancel() {
    reason = '';
    cancelError = '';
    cancelling = true;
  }

  function cancel(event: SubmitEvent) {
    event.preventDefault();
    const rcd = detail?.rcd;
    if (!rcd) return;
    void run(
      async () => {
        await cancelRcd({ id: rcd.id, reason });
        cancelling = false;
        notifyDataChanged();
      },
      (message) => (cancelError = message),
    ).then(() => {
      if (!cancelling) {
        backToList(`RCD ${rcd.number} was cancelled. Its receipts are unreported again.`);
      }
    });
  }
</script>

{#if notice}<p class="message info" role="status">{notice}</p>{/if}
{#if error}<p class="message error" role="alert">{error}</p>{/if}

{#if preview}
  <h2 bind:this={heading} tabindex="-1">Check the RCD before posting</h2>
  {#if preview.blocked.length > 0}
    <div class="message warning" role="alert">
      <p class="blocked">This RCD can't be posted yet:</p>
      <ul>
        {#each preview.blocked as item (item)}<li>{item}.</li>{/each}
      </ul>
    </div>
  {/if}
  <div class="toolbar">
    {#if preview.blocked.length === 0}
      <Button
        disabled={busy}
        onclick={() => {
          postError = '';
          confirming = true;
        }}
      >
        Post this RCD
      </Button>
    {/if}
    <Button variant="secondary" disabled={busy} onclick={() => backToList()}>
      Back to the list
    </Button>
  </div>
  <RcdReport report={preview.report} />
{:else if detail}
  <h2 bind:this={heading} tabindex="-1">RCD {detail.rcd.number}: {detail.rcd.status}</h2>
  {#if detail.rcd.reason}
    <p class="message warning">Cancelled. Reason: {detail.rcd.reason}</p>
  {/if}
  {#if detail.deposits.length > 0}
    <p>This RCD was deposited. To cancel it, cancel its deposit first, on the Deposits page.</p>
  {/if}
  <div class="toolbar">
    <Button variant="secondary" disabled={busy} onclick={() => backToList()}>
      Back to the list
    </Button>
    {#if !detail.rcd.reason}
      <Button disabled={busy} onclick={print}>Print</Button>
    {/if}
    {#if detail.rcd.canCancel}
      <Button variant="secondary" disabled={busy} onclick={askCancel}>Cancel this RCD</Button>
    {/if}
  </div>
  <RcdReport report={detail.report} />
  {#if !detail.rcd.reason}
    <div class="deposits">
      <DataTable
        caption="Deposits of this RCD"
        columns={[
          { key: 'date', label: 'Date' },
          { key: 'account', label: 'Bank account', wrap: true },
          { key: 'reference', label: 'Slip reference', wrap: true },
          { key: 'amount', label: 'Amount', align: 'end' },
        ]}
        rows={detail.deposits.map((deposit) => ({ ...deposit, id: String(deposit.id) }))}
        rowKey="id"
        empty="Not deposited yet."
      />
    </div>
  {/if}
  <RcdPrintout {detail} />
{:else if !form || !info}
  {#if !error}<p role="status">Loading the RCDs…</p>{/if}
{:else}
  <p>{form.waiting}</p>
  {#if form.ready}
    <form class="prepare" onsubmit={prepare} novalidate>
      <DateField
        label="Report receipts up to"
        bind:value={to}
        min={form.earliest}
        max={form.latest}
      />
      <Button type="submit" {busy} busyLabel="Checking…">Check and continue</Button>
    </form>
  {/if}
  <DataTable
    caption="Reports of Collections and Deposits"
    columns={[
      { key: 'number', label: 'Number' },
      { key: 'dates', label: 'Dates', wrap: true },
      { key: 'receipts', label: 'Receipts', align: 'end' },
      { key: 'total', label: 'Total', align: 'end' },
      { key: 'status', label: 'Status' },
    ]}
    {rows}
    rowKey="id"
    empty="No RCD posted yet."
    maxHeight="24rem"
  >
    {#snippet actions(row)}
      <Button variant="link" disabled={busy} onclick={() => open(row.id)}>
        Open<span class="visually-hidden"> {row.number}, {row.status}</span>
      </Button>
    {/snippet}
  </DataTable>
  {#if info.pages > 1}
    <nav class="toolbar pager" aria-label="RCD pages">
      <Button
        variant="secondary"
        disabled={busy || info.page <= 1}
        onclick={() => run(() => load(info!.page - 1))}
      >
        Newer
      </Button>
      <span role="status">Page {info.page} of {info.pages} ({info.total} RCDs)</span>
      <Button
        variant="secondary"
        disabled={busy || info.page >= info.pages}
        onclick={() => run(() => load(info!.page + 1))}
      >
        Older
      </Button>
    </nav>
  {/if}
{/if}

<ConfirmPost
  bind:open={confirming}
  title="Post this RCD?"
  {summary}
  onpost={post}
  error={postError}
/>

<Dialog bind:open={cancelling} title={`Cancel RCD ${detail?.rcd.number ?? ''}?`} {busy}>
  <form onsubmit={cancel} novalidate>
    <p>
      Its receipts become unreported again and its number can't be used again. This can't be undone.
      Keep any printed copy with the cancelled report.
    </p>
    <TextField label="Reason" bind:value={reason} maxlength={200} autofocus />
    {#if cancelError}<p class="message error" role="alert">{cancelError}</p>{/if}
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={() => (cancelling = false)}>
        Go back
      </Button>
      <Button type="submit" {busy} busyLabel="Cancelling…">Cancel RCD</Button>
    </div>
  </form>
</Dialog>

<style>
  .toolbar,
  .prepare {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    margin-bottom: 1rem;
  }
  .prepare {
    align-items: end;
  }
  .prepare :global(.field) {
    margin-bottom: 0;
  }
  .deposits {
    margin-top: 1rem;
  }
  .pager {
    align-items: center;
    margin: 0.75rem 0 0;
  }
  .blocked,
  ul {
    margin: 0;
  }
  .dialog-actions {
    justify-content: flex-end;
  }
</style>
