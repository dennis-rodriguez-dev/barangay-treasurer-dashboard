<script lang="ts">
  /**
   * Opening balances (M3-02): the first month in the app, the undeposited money on hand and each
   * bank account's balance on its first day. Rust offers the months, adds up what was typed for
   * the summary, and says when they can no longer be corrected.
   */
  import { untrack } from 'svelte';
  import {
    getOpeningBalances,
    previewOpeningBalances,
    saveOpeningBalances,
    type OpeningBalancesInfo,
    type OpeningBalancesRequest,
    type OpeningPreviewInfo,
  } from '../../api/commands';
  import Button from '../../components/Button.svelte';
  import ConfirmPost from '../../components/ConfirmPost.svelte';
  import DataTable from '../../components/DataTable.svelte';
  import PesoField from '../../components/PesoField.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import TextField from '../../components/TextField.svelte';
  import { notifyDataChanged } from '../../dashboard/refresh.svelte';
  import { messageOf, session } from '../../session.svelte';

  /** The list field works with ids; Rust takes the word. */
  const FORMS = [
    { id: 1, label: 'Cash', key: 'cash' },
    { id: 2, label: 'Checks', key: 'check' },
  ];

  interface Line {
    key: number;
    description: string;
    form: number;
    amount: string;
  }

  let info = $state<OpeningBalancesInfo | null>(null);
  let startMonthId = $state(0);
  let lines = $state<Line[]>([]);
  let accounts = $state<{ id: number; label: string; amount: string }[]>([]);
  let nextKey = 1;

  let error = $state('');
  let notice = $state('');
  let busy = $state(false);
  let preview = $state<OpeningPreviewInfo | null>(null);
  let confirming = $state(false);
  let saveError = $state('');
  /** Exactly what was previewed, so what is saved is what was confirmed. */
  let checked: OpeningBalancesRequest | null = null;

  const formLabel = (key: string) => FORMS.find((form) => form.key === key)?.label ?? key;

  const summary = $derived(
    preview
      ? [
          { label: 'Start month', value: preview.startMonth },
          { label: 'Cash on hand', value: preview.cash },
          { label: 'Checks on hand', value: preview.check },
          ...preview.accounts.map(({ label, amount }) => ({ label, value: amount })),
        ]
      : [],
  );

  function show(next: OpeningBalancesInfo) {
    info = next;
    startMonthId = next.startMonthId;
    lines = next.lines.map((line) => ({
      key: nextKey++,
      description: line.description,
      form: FORMS.find((form) => form.key === line.form)?.id ?? 1,
      amount: line.amount,
    }));
    accounts = next.accounts.map((account, index) => ({
      ...account,
      label: next.accountLabels[index]?.label ?? '',
    }));
  }

  $effect(() => {
    untrack(
      () =>
        void (async () => {
          try {
            show(await getOpeningBalances());
          } catch (failure) {
            if (!session.handle(failure)) error = messageOf(failure);
          }
        })(),
    );
  });

  async function check(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    error = '';
    notice = '';
    saveError = '';
    const request: OpeningBalancesRequest = {
      startMonthId,
      lines: lines.map(({ description, form, amount }) => ({
        description,
        form: FORMS.find((item) => item.id === form)?.key ?? '',
        amount,
      })),
      accounts: accounts.map(({ id, amount }) => ({ id, amount })),
    };
    try {
      preview = await previewOpeningBalances(request);
      checked = request;
      confirming = true;
    } catch (failure) {
      if (!session.handle(failure)) error = messageOf(failure);
    } finally {
      busy = false;
    }
  }

  async function save() {
    if (!checked) return;
    saveError = '';
    try {
      show(await saveOpeningBalances(checked));
    } catch (failure) {
      if (!session.handle(failure)) saveError = messageOf(failure);
      throw failure;
    }
    notice = 'The opening balances were saved.';
    notifyDataChanged();
  }
</script>

{#if notice}<p class="message info" role="status">{notice}</p>{/if}
{#if !info}
  {#if error}
    <p class="message error" role="alert">{error}</p>
  {:else}
    <p role="status">Loading the opening balances…</p>
  {/if}
{:else if info.notReady}
  <p class="message warning">{info.notReady}</p>
{:else if info.locked}
  <p class="message info">These can't be changed now: {info.locked}.</p>
  <p>Start month: <strong>{info.startMonth}</strong></p>
  <div class="tables">
    <DataTable
      caption="Undeposited money on hand"
      columns={[
        { key: 'description', label: 'Description', wrap: true },
        { key: 'form', label: 'Kind' },
        { key: 'amount', label: 'Amount', align: 'end' },
      ]}
      rows={info.lines.map((line, index) => ({
        id: String(index),
        description: line.description,
        form: formLabel(line.form),
        amount: `₱${line.amount}`,
      }))}
      rowKey="id"
      empty="Nothing was on hand."
      maxHeight="16rem"
    />
    <DataTable
      caption="Bank balances"
      columns={[
        { key: 'label', label: 'Bank account', wrap: true },
        { key: 'amount', label: 'Balance', align: 'end' },
      ]}
      rows={accounts.map((account) => ({
        id: String(account.id),
        label: account.label,
        amount: `₱${account.amount}`,
      }))}
      rowKey="id"
      empty="No bank accounts."
      maxHeight="16rem"
    />
  </div>
{:else}
  <p class="intro">
    What the barangay had on the first day of its first month in this app. You can correct these
    until a deposit uses the money on hand or the month is closed.
  </p>
  <form onsubmit={check} novalidate>
    <div class="month">
      <SelectField
        label="Start month"
        bind:value={startMonthId}
        options={info.months}
        placeholder="Choose the first month"
      />
    </div>

    <h2>Cash and checks not yet deposited</h2>
    <p class="intro">Add one line for each amount you will deposit separately. None is fine.</p>
    {#each lines as line, index (line.key)}
      <div class="line" role="group" aria-label={`Money on hand, line ${index + 1}`}>
        <TextField label="Description" bind:value={line.description} maxlength={100} />
        <SelectField label="Kind" bind:value={line.form} options={FORMS} />
        <PesoField label="Amount" bind:value={line.amount} />
        <Button
          variant="link"
          onclick={() => (lines = lines.filter((item) => item.key !== line.key))}
        >
          Remove<span class="visually-hidden"> line {index + 1}</span>
        </Button>
      </div>
    {/each}
    {#if lines.length < info.maxLines}
      <Button
        variant="link"
        onclick={() => lines.push({ key: nextKey++, description: '', form: 1, amount: '' })}
      >
        Add money on hand
      </Button>
    {/if}

    <h2>Balance of each bank account</h2>
    {#if accounts.length === 0}
      <p class="intro">Add your bank accounts first, on the Bank accounts tab.</p>
    {/if}
    <div class="accounts">
      {#each accounts as account (account.id)}
        <PesoField label={account.label} bind:value={account.amount} />
      {/each}
    </div>

    {#if error}<p class="message error" role="alert">{error}</p>{/if}
    <div class="form-actions">
      <Button type="submit" {busy} busyLabel="Checking…">Check and continue</Button>
    </div>
  </form>
{/if}

<ConfirmPost
  bind:open={confirming}
  title="Save the opening balances?"
  {summary}
  note="Every later balance starts from these amounts. Check them against your cashbooks and bank statements."
  action="Save"
  busyLabel="Saving…"
  onpost={save}
  error={saveError}
/>

<style>
  .intro {
    color: var(--text-muted);
  }
  form {
    max-width: 60rem;
  }
  .month {
    max-width: 20rem;
  }
  h2 {
    margin: 1rem 0 0.5rem;
    font-size: 1.05rem;
  }
  .line {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 1fr) minmax(0, 1fr) 4.5rem;
    gap: 0 1rem;
    align-items: center;
  }
  .accounts,
  .tables {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(18rem, 100%), 1fr));
    gap: 0 1rem;
    align-items: end;
  }
  .tables {
    gap: 1rem;
    align-items: start;
  }
</style>
