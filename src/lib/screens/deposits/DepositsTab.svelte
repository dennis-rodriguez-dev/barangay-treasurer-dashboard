<script lang="ts">
  /**
   * Deposits (M3-03). The Treasurer ticks what was deposited; Rust works out the amount and says
   * what stops it. A posted deposit is never edited or deleted, only cancelled with a reason.
   */
  import { untrack } from 'svelte';
  import {
    cancelDeposit,
    getDeposit,
    getDepositForm,
    listDeposits,
    postDeposit,
    previewDeposit,
    type DepositDetailInfo,
    type DepositFormInfo,
    type DepositItemInfo,
    type DepositPreviewInfo,
    type DepositRequest,
    type DepositsInfo,
  } from '../../api/commands';
  import Button from '../../components/Button.svelte';
  import ConfirmPost from '../../components/ConfirmPost.svelte';
  import DataTable from '../../components/DataTable.svelte';
  import DateField from '../../components/DateField.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import TextField from '../../components/TextField.svelte';
  import { notifyDataChanged } from '../../dashboard/refresh.svelte';
  import { messageOf, session } from '../../session.svelte';

  let info = $state<DepositsInfo | null>(null);
  let form = $state<DepositFormInfo | null>(null);
  let error = $state('');
  let notice = $state('');
  let busy = $state(false);

  /** The deposit being recorded. */
  let recording = $state(false);
  let date = $state('');
  let bankAccountId = $state(0);
  let reference = $state('');
  let ticked = $state<string[]>([]);
  let preview = $state<DepositPreviewInfo | null>(null);
  let confirming = $state(false);
  let postError = $state('');
  /** Exactly what was previewed, so what is posted is what was confirmed. */
  let checked: DepositRequest | null = null;

  /** A posted or cancelled deposit being read. */
  let detail = $state<DepositDetailInfo | null>(null);
  let cancelling = $state(false);
  let reason = $state('');
  let cancelError = $state('');

  let heading = $state<HTMLHeadingElement>();
  let lastHeading: HTMLHeadingElement | undefined;

  const itemColumns = [
    { key: 'description' as const, label: 'Collection', wrap: true },
    { key: 'date' as const, label: 'Up to' },
    { key: 'form' as const, label: 'Kind' },
    { key: 'amount' as const, label: 'Amount', align: 'end' as const },
  ];
  const itemRows = (items: DepositItemInfo[]) => items.map((item) => ({ ...item }));

  const summary = $derived(
    preview
      ? [
          { label: 'Date', value: preview.date },
          { label: 'Bank account', value: preview.account },
          { label: 'Slip reference', value: preview.reference },
          ...preview.items.map((item, index) => ({
            label: `Collection ${index + 1}`,
            value: `${item.description}, ${item.form.toLowerCase()}: ${item.amount}`,
          })),
          { label: 'Total deposit', value: preview.total },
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
    const [nextForm, nextInfo] = await Promise.all([getDepositForm(), listDeposits({ page })]);
    form = nextForm;
    info = nextInfo;
  }

  $effect(() => {
    untrack(() => void run(() => load(1)));
  });

  /** A new screen gives its heading the focus, once any dialog has closed. */
  $effect(() => {
    if (heading && heading !== lastHeading && !confirming) {
      heading.focus();
      lastHeading = heading;
    }
  });

  function startRecording() {
    if (!form) return;
    notice = '';
    error = '';
    date = form.today;
    bankAccountId = form.accounts.length === 1 ? form.accounts[0]!.id : 0;
    reference = '';
    ticked = [];
    recording = true;
  }

  function check(event: SubmitEvent) {
    event.preventDefault();
    postError = '';
    void run(async () => {
      const request = { date, bankAccountId, reference, items: $state.snapshot(ticked) };
      preview = await previewDeposit(request);
      checked = request;
      confirming = true;
    });
  }

  async function post() {
    if (!checked) return;
    postError = '';
    try {
      detail = await postDeposit(checked);
    } catch (failure) {
      if (!session.handle(failure)) postError = messageOf(failure);
      throw failure;
    }
    recording = false;
    notice = `The deposit of ${detail.deposit.total} was posted.`;
    notifyDataChanged();
  }

  function open(id: string) {
    notice = '';
    void run(async () => {
      detail = await getDeposit({ id: Number(id) });
    });
  }

  function backToList(message = '') {
    recording = false;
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
    const deposit = detail?.deposit;
    if (!deposit) return;
    void run(
      async () => {
        await cancelDeposit({ id: deposit.id, reason });
        cancelling = false;
        notifyDataChanged();
      },
      (message) => (cancelError = message),
    ).then(() => {
      if (!cancelling) {
        backToList(`Deposit ${deposit.reference} was cancelled. Its collections are undeposited.`);
      }
    });
  }
</script>

{#if notice}<p class="message info" role="status">{notice}</p>{/if}

{#if recording && form}
  <h2 bind:this={heading} tabindex="-1">Record a deposit</h2>
  <form onsubmit={check} novalidate>
    <div class="row">
      <DateField label="Date on the slip" bind:value={date} min={form.earliest} max={form.today} />
      <SelectField
        label="Bank account"
        bind:value={bankAccountId}
        options={form.accounts}
        placeholder="Choose a bank account"
      />
      <TextField label="Deposit slip reference" bind:value={reference} maxlength={40} />
    </div>
    <DataTable
      caption="Tick what was deposited"
      columns={itemColumns}
      rows={itemRows(form.items)}
      rowKey="key"
      maxHeight="18rem"
      actionsLabel="Deposited"
    >
      {#snippet actions(row)}
        <label class="tick">
          <input type="checkbox" value={row.key} bind:group={ticked} />
          <span class="visually-hidden">{row.description}, {row.form}</span>
        </label>
      {/snippet}
    </DataTable>
    {#if error}<p class="message error refusal" role="alert">{error}</p>{/if}
    <div class="form-actions">
      <Button type="submit" {busy} busyLabel="Checking…">Check and continue</Button>
      <Button variant="secondary" disabled={busy} onclick={() => backToList()}>
        Back to the list
      </Button>
    </div>
  </form>
{:else if detail}
  {@const deposit = detail.deposit}
  {#if error}<p class="message error" role="alert">{error}</p>{/if}
  <h2 bind:this={heading} tabindex="-1">Deposit {deposit.reference}: {deposit.status}</h2>
  {#if deposit.reason}
    <p class="message warning">Cancelled. Reason: {deposit.reason}</p>
  {/if}
  <div class="toolbar">
    <Button variant="secondary" disabled={busy} onclick={() => backToList()}>
      Back to the list
    </Button>
    {#if deposit.canCancel}
      <Button variant="secondary" disabled={busy} onclick={askCancel}>Cancel this deposit</Button>
    {/if}
  </div>
  <p>{deposit.date} · {deposit.account} · <strong>{deposit.total}</strong></p>
  <DataTable
    caption="What it covers"
    columns={itemColumns}
    rows={itemRows(detail.items)}
    rowKey="key"
    maxHeight="20rem"
  />
{:else}
  {#if error}<p class="message error" role="alert">{error}</p>{/if}
  {#if !form || !info}
    {#if !error}<p role="status">Loading the deposits…</p>{/if}
  {:else}
    {#if form.notReady}
      <p class="message warning">{form.notReady}</p>
    {:else if form.items.length === 0}
      <p>Every collection in a posted RCD is already deposited.</p>
    {:else}
      <div class="toolbar">
        <Button disabled={busy} onclick={startRecording}>Record a deposit</Button>
      </div>
    {/if}
    <div class="tables">
      {#if form.items.length > 0}
        <DataTable
          caption="Not yet deposited"
          columns={itemColumns}
          rows={itemRows(form.items)}
          rowKey="key"
          maxHeight="14rem"
        />
      {/if}
      <DataTable
        caption="Deposits"
        columns={[
          { key: 'date', label: 'Date' },
          { key: 'account', label: 'Bank account', wrap: true },
          { key: 'reference', label: 'Slip reference', wrap: true },
          { key: 'total', label: 'Amount', align: 'end' },
          { key: 'status', label: 'Status' },
        ]}
        rows={info.deposits.map((deposit) => ({
          id: String(deposit.id),
          date: deposit.date,
          account: deposit.account,
          reference: deposit.reference,
          total: deposit.total,
          status: deposit.status,
        }))}
        rowKey="id"
        empty="No deposits yet."
        maxHeight="24rem"
      >
        {#snippet actions(row)}
          <Button variant="link" disabled={busy} onclick={() => open(row.id)}>
            Open<span class="visually-hidden"> {row.reference}, {row.status}</span>
          </Button>
        {/snippet}
      </DataTable>
    </div>
    {#if info.pages > 1}
      <nav class="toolbar pager" aria-label="Deposit pages">
        <Button
          variant="secondary"
          disabled={busy || info.page <= 1}
          onclick={() => run(() => load(info!.page - 1))}
        >
          Newer
        </Button>
        <span role="status">Page {info.page} of {info.pages} ({info.total} deposits)</span>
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
{/if}

<ConfirmPost
  bind:open={confirming}
  title="Post this deposit?"
  {summary}
  onpost={post}
  error={postError}
/>

<Dialog bind:open={cancelling} title={`Cancel deposit ${detail?.deposit.reference ?? ''}?`} {busy}>
  <form onsubmit={cancel} novalidate>
    <p>What it covers becomes undeposited again. This can't be undone.</p>
    <TextField label="Reason" bind:value={reason} maxlength={200} autofocus />
    {#if cancelError}<p class="message error" role="alert">{cancelError}</p>{/if}
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={() => (cancelling = false)}>
        Go back
      </Button>
      <Button type="submit" {busy} busyLabel="Cancelling…">Cancel deposit</Button>
    </div>
  </form>
</Dialog>

<style>
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    margin-bottom: 1rem;
  }
  .row {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0 1rem;
  }
  .tables {
    display: grid;
    /* A grid item is as wide as its content unless told otherwise. */
    grid-template-columns: minmax(0, 1fr);
    gap: 1rem;
  }
  .tick {
    padding: 0.15rem 0.5rem;
  }
  .tick input {
    width: 1.15rem;
    height: 1.15rem;
  }
  .refusal {
    margin-top: 1rem;
  }
  .pager {
    align-items: center;
    margin: 0.75rem 0 0;
  }
  .dialog-actions {
    justify-content: flex-end;
  }
</style>
