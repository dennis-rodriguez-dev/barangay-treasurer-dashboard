<script lang="ts">
  /**
   * Disbursement vouchers (M6-04): each is posted with its check and obligates its budget items
   * at once. A posted voucher is never edited or deleted. While its month is open it can be
   * cancelled with a reason, and a spoiled check can be replaced (M6-07).
   */
  import { untrack } from 'svelte';
  import {
    cancelVoucher,
    getVoucher,
    getVoucherForm,
    listVouchers,
    postVoucher,
    previewVoucher,
    replaceCheck,
    type VoucherDetailInfo,
    type VoucherFormInfo,
    type VoucherPreviewInfo,
    type VoucherRequest,
    type VouchersInfo,
  } from '../../api/commands';
  import Button from '../../components/Button.svelte';
  import ConfirmPost from '../../components/ConfirmPost.svelte';
  import DataTable from '../../components/DataTable.svelte';
  import DateField from '../../components/DateField.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import PesoField from '../../components/PesoField.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import TextField from '../../components/TextField.svelte';
  import { notifyDataChanged } from '../../dashboard/refresh.svelte';
  import { messageOf, session } from '../../session.svelte';

  /** The payee choice for a name that is typed. Supplier ids start at 1. */
  const TYPED = -1;

  interface Line {
    /** Identifies the line on screen only. */
    key: number;
    itemId: number;
    amount: string;
  }
  let nextKey = 1;
  const emptyLine = (): Line => ({ key: nextKey++, itemId: 0, amount: '' });

  let info = $state<VouchersInfo | null>(null);
  let form = $state<VoucherFormInfo | null>(null);
  let query = $state('');
  let searched = $state('');
  let error = $state('');
  let notice = $state('');
  let busy = $state(false);

  /** The voucher being recorded. */
  let recording = $state(false);
  let date = $state('');
  let payee = $state(0);
  let payeeName = $state('');
  let payeeAddress = $state('');
  let payeeTin = $state('');
  let particulars = $state('');
  let bankAccountId = $state(0);
  let checkNumber = $state('');
  let lines = $state<Line[]>([]);
  let preview = $state<VoucherPreviewInfo | null>(null);
  let confirming = $state(false);
  let postError = $state('');
  /** Exactly what was previewed, so what is posted is what was confirmed. */
  let checked: VoucherRequest | null = null;
  /** The date whose budget items are shown. */
  let itemsDate = '';

  /** A posted or cancelled voucher being read. */
  let detail = $state<VoucherDetailInfo | null>(null);
  let asking = $state(false);
  let replacing = $state(false);
  let newNumber = $state('');
  let reason = $state('');
  let askError = $state('');

  let heading = $state<HTMLHeadingElement>();
  let lastHeading: HTMLHeadingElement | undefined;

  const summary = $derived(
    preview
      ? [
          { label: 'Date', value: preview.date },
          { label: 'Payee', value: preview.payee },
          ...(preview.address ? [{ label: 'Address', value: preview.address }] : []),
          ...(preview.tin ? [{ label: 'TIN', value: preview.tin }] : []),
          { label: 'Particulars', value: preview.particulars },
          { label: 'Bank account', value: preview.account },
          { label: 'Check number', value: preview.checkNumber },
          ...preview.lines.map((line, index) => ({
            label: `Charged to ${index + 1}`,
            value: `${line.label}: ${line.amount}`,
          })),
          { label: 'Total', value: preview.total },
          ...(preview.warning ? [{ label: 'Warning', value: preview.warning }] : []),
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
    const next = await listVouchers({ query: searched, page });
    // Only who may post can ask for the form.
    if (next.canPost && !form) form = await getVoucherForm({ date: '' });
    info = next;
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

  /** Another date can have another budget, and less or more left of each item. */
  $effect(() => {
    if (!recording || !date || date === itemsDate) return;
    const wanted = date;
    itemsDate = wanted;
    getVoucherForm({ date: wanted }).then(
      (next) => {
        if (wanted !== itemsDate) return;
        form = next;
        for (const line of lines) {
          if (!next.items.some(({ id }) => id === line.itemId)) line.itemId = 0;
        }
      },
      (failure) => {
        if (!session.handle(failure) && wanted === itemsDate) error = messageOf(failure);
      },
    );
  });

  function search(event: SubmitEvent) {
    event.preventDefault();
    searched = query;
    notice = '';
    void run(() => load(1));
  }

  function startRecording() {
    notice = '';
    void run(async () => {
      const next = await getVoucherForm({ date: '' });
      form = next;
      itemsDate = date = next.today;
      payee = next.suppliers.length === 0 ? TYPED : 0;
      payeeName = payeeAddress = payeeTin = particulars = checkNumber = '';
      bankAccountId = next.bankAccounts.length === 1 ? next.bankAccounts[0]!.id : 0;
      lines = [emptyLine()];
      recording = true;
    });
  }

  function check(event: SubmitEvent) {
    event.preventDefault();
    postError = '';
    void run(async () => {
      const typed = payee === TYPED;
      const request = {
        date,
        supplierId: typed ? null : payee,
        payeeName: typed ? payeeName : '',
        payeeAddress: typed ? payeeAddress : '',
        payeeTin: typed ? payeeTin : '',
        particulars,
        bankAccountId,
        checkNumber,
        lines: lines.map(({ itemId, amount }) => ({ itemId, amount })),
      };
      preview = await previewVoucher(request);
      checked = request;
      confirming = true;
    });
  }

  async function post() {
    if (!checked) return;
    postError = '';
    try {
      detail = await postVoucher(checked);
    } catch (failure) {
      if (!session.handle(failure)) postError = messageOf(failure);
      throw failure;
    }
    recording = false;
    notice = `Voucher ${detail.voucher.number} was posted.`;
    notifyDataChanged();
  }

  function open(id: string) {
    notice = '';
    void run(async () => {
      detail = await getVoucher({ id: Number(id) });
    });
  }

  function backToList() {
    recording = false;
    detail = null;
    notice = '';
    void run(() => load(info?.page ?? 1));
  }

  function ask(toReplace: boolean) {
    replacing = toReplace;
    newNumber = reason = askError = '';
    asking = true;
  }

  function answer(event: SubmitEvent) {
    event.preventDefault();
    const id = detail?.voucher.id;
    if (id === undefined) return;
    void run(
      async () => {
        detail = replacing
          ? await replaceCheck({ id, checkNumber: newNumber, reason })
          : await cancelVoucher({ id, reason });
        const { number, checkNumber: current } = detail.voucher;
        notice = replacing
          ? `The check of voucher ${number} is now ${current}.`
          : `Voucher ${number} and its check were cancelled.`;
        asking = false;
        notifyDataChanged();
      },
      (message) => (askError = message),
    );
  }

  /** The button that opened the dialog is gone once the voucher is cancelled. */
  function answered() {
    if (detail && !detail.canCancel) heading?.focus();
  }
</script>

{#if notice}<p class="message info" role="status">{notice}</p>{/if}

{#if recording && form}
  <h2 bind:this={heading} tabindex="-1">Record a voucher</h2>
  <form onsubmit={check} novalidate>
    <div class="row">
      <DateField
        label="Date of the voucher and check"
        bind:value={date}
        min={form.earliest}
        max={form.today}
      />
      <SelectField
        label="Bank account"
        bind:value={bankAccountId}
        options={form.bankAccounts}
        placeholder="Choose a bank account"
      />
      <TextField label="Check number" bind:value={checkNumber} maxlength={20} />
    </div>
    <SelectField
      label="Payee"
      bind:value={payee}
      options={[{ id: TYPED, label: 'Not in the directory: type the name' }, ...form.suppliers]}
      placeholder="Choose a payee"
    />
    {#if payee === TYPED}
      <div class="row">
        <TextField label="Payee name" bind:value={payeeName} maxlength={100} />
        <TextField label="Address (optional)" bind:value={payeeAddress} maxlength={200} />
        <TextField label="TIN (optional)" bind:value={payeeTin} maxlength={40} />
      </div>
    {/if}
    <TextField label="Particulars" bind:value={particulars} maxlength={200} />
    {#if form.itemsNote}<p class="message warning">{form.itemsNote}</p>{/if}
    {#each lines as line, index (line.key)}
      <div class="line" role="group" aria-label={`Line ${index + 1}`}>
        <SelectField
          label="Charged to"
          bind:value={line.itemId}
          options={form.items}
          placeholder="Choose a budget item"
        />
        <PesoField label="Amount" bind:value={line.amount} />
        {#if lines.length > 1}
          <Button
            variant="link"
            onclick={() => (lines = lines.filter((item) => item.key !== line.key))}
          >
            Remove<span class="visually-hidden"> line {index + 1}</span>
          </Button>
        {/if}
      </div>
    {/each}
    {#if lines.length < form.maxLines}
      <Button variant="link" onclick={() => lines.push(emptyLine())}>Add another line</Button>
    {/if}
    {#if error}<p class="message error" role="alert">{error}</p>{/if}
    <div class="form-actions">
      <Button type="submit" {busy} busyLabel="Checking…">Check and continue</Button>
      <Button variant="secondary" disabled={busy} onclick={backToList}>Back to the list</Button>
    </div>
  </form>
{:else if detail}
  {@const voucher = detail.voucher}
  {#if error}<p class="message error" role="alert">{error}</p>{/if}
  <h2 bind:this={heading} tabindex="-1">Voucher {voucher.number}: {voucher.status}</h2>
  {#if voucher.reason}
    <p class="message warning">Cancelled. Reason: {voucher.reason}</p>
  {/if}
  <div class="toolbar">
    <Button variant="secondary" disabled={busy} onclick={backToList}>Back to the list</Button>
    {#if detail.canReplaceCheck}
      <Button variant="secondary" disabled={busy} onclick={() => ask(true)}>
        Replace a spoiled check
      </Button>
    {/if}
    {#if detail.canCancel}
      <Button variant="secondary" disabled={busy} onclick={() => ask(false)}>
        Cancel this voucher
      </Button>
    {/if}
  </div>
  <p>
    {[voucher.payee, detail.address, detail.tin && `TIN ${detail.tin}`].filter(Boolean).join(' · ')}
  </p>
  <p>{voucher.date} · {voucher.particulars} · <strong>{voucher.total}</strong></p>
  <DataTable
    caption="Charged to"
    columns={[
      { key: 'label', label: 'Budget item', wrap: true },
      { key: 'amount', label: 'Amount', align: 'end' },
    ]}
    rows={detail.lines.map((line, index) => ({ ...line, key: String(index) }))}
    rowKey="key"
    maxHeight="16rem"
  />
  <div class="gap"></div>
  <DataTable
    caption="Checks"
    columns={[
      { key: 'number', label: 'Check number' },
      { key: 'account', label: 'Bank account', wrap: true },
      { key: 'status', label: 'Status' },
      { key: 'reason', label: 'Reason', wrap: true },
    ]}
    rows={detail.checks.map(({ id, number, account, status, reason: why }) => ({
      id: String(id),
      number,
      account,
      status,
      reason: why,
    }))}
    rowKey="id"
    maxHeight="12rem"
  />
{:else}
  {#if error}<p class="message error" role="alert">{error}</p>{/if}
  {#if !info}
    {#if !error}<p role="status">Loading the vouchers…</p>{/if}
  {:else}
    {#if info.canPost && form?.notReady}
      <p class="message warning">{form.notReady}</p>
    {/if}
    <div class="toolbar">
      <form class="search" role="search" onsubmit={search}>
        <TextField
          label="Search by number, payee, particulars or check"
          bind:value={query}
          maxlength={100}
        />
        <Button type="submit" variant="secondary" disabled={busy}>Search</Button>
      </form>
      {#if info.canPost && form && !form.notReady}
        <Button disabled={busy} onclick={startRecording}>Record a voucher</Button>
      {/if}
    </div>
    <DataTable
      caption={searched.trim()
        ? `Vouchers matching “${searched.trim()}”: ${info.total}`
        : `Vouchers: ${info.total}`}
      columns={[
        { key: 'date', label: 'Date' },
        { key: 'number', label: 'Number' },
        { key: 'purpose', label: 'Payee and particulars', wrap: true },
        { key: 'checkNumber', label: 'Check' },
        { key: 'total', label: 'Amount', align: 'end' },
        { key: 'status', label: 'Status' },
      ]}
      rows={info.vouchers.map((voucher) => ({
        ...voucher,
        id: String(voucher.id),
        purpose: `${voucher.payee}: ${voucher.particulars}`,
      }))}
      rowKey="id"
      empty={searched.trim() ? 'No voucher matches the search.' : 'No vouchers yet.'}
      maxHeight="24rem"
    >
      {#snippet actions(row)}
        <Button variant="link" disabled={busy} onclick={() => open(row.id)}>
          Open<span class="visually-hidden"> {row.number}</span>
        </Button>
      {/snippet}
    </DataTable>
    {#if info.pages > 1}
      <nav class="toolbar pager" aria-label="Voucher pages">
        <Button
          variant="secondary"
          disabled={busy || info.page <= 1}
          onclick={() => run(() => load(info!.page - 1))}
        >
          Newer
        </Button>
        <span role="status">Page {info.page} of {info.pages}</span>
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
  title="Post this voucher and its check?"
  {summary}
  onpost={post}
  error={postError}
/>

<Dialog
  bind:open={asking}
  title={replacing
    ? `Replace check ${detail?.voucher.checkNumber ?? ''}?`
    : `Cancel voucher ${detail?.voucher.number ?? ''}?`}
  {busy}
  onclose={answered}
>
  <form onsubmit={answer} novalidate>
    {#if replacing}
      <p>
        The date, payee and amount stay the same. The old number stays in the check register as
        cancelled.
      </p>
      <TextField label="New check number" bind:value={newNumber} maxlength={20} />
    {:else}
      <p>
        Its check is cancelled too, and its budget is free again. Both numbers stay used. This can't
        be undone.
      </p>
    {/if}
    <TextField label="Reason" bind:value={reason} maxlength={200} />
    {#if askError}<p class="message error" role="alert">{askError}</p>{/if}
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={() => (asking = false)}>Go back</Button>
      <Button type="submit" {busy} busyLabel="Saving…">
        {replacing ? 'Replace check' : 'Cancel voucher'}
      </Button>
    </div>
  </form>
</Dialog>

<style>
  form {
    max-width: 60rem;
  }
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: end;
    margin-bottom: 1rem;
  }
  .search {
    display: flex;
    gap: 0.5rem;
    align-items: end;
  }
  .search :global(.field) {
    min-width: 22rem;
    margin-bottom: 0;
  }
  .row {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0 1rem;
  }
  .line {
    display: grid;
    grid-template-columns: minmax(0, 3fr) minmax(0, 1fr) 4.5rem;
    gap: 0 1rem;
    align-items: center;
  }
  .pager {
    align-items: center;
    margin: 0.75rem 0 0;
  }
  .gap {
    height: 1rem;
  }
  .dialog-actions {
    justify-content: flex-end;
  }
</style>
