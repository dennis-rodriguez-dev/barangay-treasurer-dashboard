<script lang="ts">
  /**
   * Bank credits (M3-05): money the bank credits directly, such as the National Tax Allotment.
   * It appears in cash in bank only. Rust checks every rule and adds up the lines. A posted
   * credit is never edited or deleted, only cancelled with a reason.
   */
  import { untrack } from 'svelte';
  import {
    cancelBankCredit,
    getBankCredit,
    getBankCreditForm,
    listBankCredits,
    postBankCredit,
    previewBankCredit,
    type BankCreditDetailInfo,
    type BankCreditFormInfo,
    type BankCreditPreviewInfo,
    type BankCreditRequest,
    type BankCreditsInfo,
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
  import AccountLines, {
    lineRequests,
    startLines,
    type Line,
  } from '../collections/AccountLines.svelte';

  let info = $state<BankCreditsInfo | null>(null);
  let form = $state<BankCreditFormInfo | null>(null);
  let error = $state('');
  let notice = $state('');
  let busy = $state(false);

  /** The credit being recorded. */
  let recording = $state(false);
  let date = $state('');
  let bankAccountId = $state(0);
  let reference = $state('');
  let source = $state('');
  let lines = $state<Line[]>([]);
  let preview = $state<BankCreditPreviewInfo | null>(null);
  let confirming = $state(false);
  let postError = $state('');
  /** Exactly what was previewed, so what is posted is what was confirmed. */
  let checked: BankCreditRequest | null = null;

  /** A posted or cancelled credit being read. */
  let detail = $state<BankCreditDetailInfo | null>(null);
  let cancelling = $state(false);
  let reason = $state('');
  let cancelError = $state('');

  let heading = $state<HTMLHeadingElement>();
  let lastHeading: HTMLHeadingElement | undefined;

  const summary = $derived(
    preview
      ? [
          { label: 'Date', value: preview.date },
          { label: 'Bank account', value: preview.account },
          { label: 'Bank reference', value: preview.reference },
          { label: 'From', value: preview.source },
          ...preview.lines.map((line, index) => ({
            label: `Line ${index + 1}`,
            value: `${line.label}: ${line.amount}`,
          })),
          { label: 'Total', value: preview.total },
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
    [form, info] = await Promise.all([getBankCreditForm(), listBankCredits({ page })]);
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
    bankAccountId = form.bankAccounts.length === 1 ? form.bankAccounts[0]!.id : 0;
    reference = '';
    source = '';
    lines = startLines(form);
    recording = true;
  }

  function check(event: SubmitEvent) {
    event.preventDefault();
    postError = '';
    void run(async () => {
      const request = { date, bankAccountId, reference, source, lines: lineRequests(lines) };
      preview = await previewBankCredit(request);
      checked = request;
      confirming = true;
    });
  }

  async function post() {
    if (!checked) return;
    postError = '';
    try {
      detail = await postBankCredit(checked);
    } catch (failure) {
      if (!session.handle(failure)) postError = messageOf(failure);
      throw failure;
    }
    recording = false;
    notice = `The bank credit of ${detail.credit.total} was posted.`;
    notifyDataChanged();
  }

  function open(id: string) {
    notice = '';
    void run(async () => {
      detail = await getBankCredit({ id: Number(id) });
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
    const credit = detail?.credit;
    if (!credit) return;
    void run(
      async () => {
        await cancelBankCredit({ id: credit.id, reason });
        cancelling = false;
        notifyDataChanged();
      },
      (message) => (cancelError = message),
    ).then(() => {
      if (!cancelling) backToList(`Bank credit ${credit.reference} was cancelled.`);
    });
  }
</script>

{#if notice}<p class="message info" role="status">{notice}</p>{/if}

{#if recording && form}
  <h2 bind:this={heading} tabindex="-1">Record a bank credit</h2>
  <form onsubmit={check} novalidate>
    <div class="row">
      <DateField
        label="Date credited by the bank"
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
      <TextField label="Bank reference" bind:value={reference} maxlength={40} />
    </div>
    <TextField
      label="From"
      bind:value={source}
      maxlength={100}
      hint="For example: National Tax Allotment, December."
    />
    <AccountLines bind:lines options={form} accountLabel="Credited for" />
    {#if error}<p class="message error" role="alert">{error}</p>{/if}
    <div class="form-actions">
      <Button type="submit" {busy} busyLabel="Checking…">Check and continue</Button>
      <Button variant="secondary" disabled={busy} onclick={() => backToList()}>
        Back to the list
      </Button>
    </div>
  </form>
{:else if detail}
  {@const credit = detail.credit}
  {#if error}<p class="message error" role="alert">{error}</p>{/if}
  <h2 bind:this={heading} tabindex="-1">Bank credit {credit.reference}: {credit.status}</h2>
  {#if credit.reason}
    <p class="message warning">Cancelled. Reason: {credit.reason}</p>
  {/if}
  <div class="toolbar">
    <Button variant="secondary" disabled={busy} onclick={() => backToList()}>
      Back to the list
    </Button>
    {#if credit.canCancel}
      <Button variant="secondary" disabled={busy} onclick={askCancel}>Cancel this credit</Button>
    {/if}
  </div>
  <p>{credit.date} · {credit.account} · {credit.source} · <strong>{credit.total}</strong></p>
  <DataTable
    caption="What it is for"
    columns={[
      { key: 'label', label: 'Income account and fund', wrap: true },
      { key: 'amount', label: 'Amount', align: 'end' },
    ]}
    rows={detail.lines.map((line, index) => ({ ...line, key: String(index) }))}
    rowKey="key"
    maxHeight="20rem"
  />
{:else}
  {#if error}<p class="message error" role="alert">{error}</p>{/if}
  {#if !form || !info}
    {#if !error}<p role="status">Loading the bank credits…</p>{/if}
  {:else}
    <p>
      Money the bank credits directly, such as the National Tax Allotment. It goes to cash in bank
      only and needs no official receipt here.
    </p>
    {#if form.notReady}
      <p class="message warning">{form.notReady}</p>
    {:else}
      <div class="toolbar">
        <Button disabled={busy} onclick={startRecording}>Record a bank credit</Button>
      </div>
    {/if}
    <DataTable
      caption="Bank credits"
      columns={[
        { key: 'date', label: 'Date' },
        { key: 'account', label: 'Bank account', wrap: true },
        { key: 'reference', label: 'Bank reference', wrap: true },
        { key: 'source', label: 'From', wrap: true },
        { key: 'total', label: 'Amount', align: 'end' },
        { key: 'status', label: 'Status' },
      ]}
      rows={info.credits.map((credit) => ({
        id: String(credit.id),
        date: credit.date,
        account: credit.account,
        reference: credit.reference,
        source: credit.source,
        total: credit.total,
        status: credit.status,
      }))}
      rowKey="id"
      empty="No bank credits yet."
      maxHeight="24rem"
    >
      {#snippet actions(row)}
        <Button variant="link" disabled={busy} onclick={() => open(row.id)}>
          Open<span class="visually-hidden"> {row.reference}, {row.status}</span>
        </Button>
      {/snippet}
    </DataTable>
    {#if info.pages > 1}
      <nav class="toolbar pager" aria-label="Bank credit pages">
        <Button
          variant="secondary"
          disabled={busy || info.page <= 1}
          onclick={() => run(() => load(info!.page - 1))}
        >
          Newer
        </Button>
        <span role="status">Page {info.page} of {info.pages} ({info.total} bank credits)</span>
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
  title="Post this bank credit?"
  {summary}
  onpost={post}
  error={postError}
/>

<Dialog
  bind:open={cancelling}
  title={`Cancel bank credit ${detail?.credit.reference ?? ''}?`}
  {busy}
>
  <form onsubmit={cancel} novalidate>
    <p>It leaves the cash in bank book. This can't be undone.</p>
    <TextField label="Reason" bind:value={reason} maxlength={200} autofocus />
    {#if cancelError}<p class="message error" role="alert">{cancelError}</p>{/if}
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={() => (cancelling = false)}>
        Go back
      </Button>
      <Button type="submit" {busy} busyLabel="Cancelling…">Cancel credit</Button>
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
    margin-bottom: 1rem;
  }
  .row {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0 1rem;
  }
  .pager {
    align-items: center;
    margin: 0.75rem 0 0;
  }
  .dialog-actions {
    justify-content: flex-end;
  }
</style>
