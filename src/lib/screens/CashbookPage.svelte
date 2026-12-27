<script lang="ts">
  /**
   * The cashbooks (M3-06, decision 0017): cash in treasury and cash in bank, one month at a
   * time. Rust computes every line and balance from posted records. Nothing here can be typed
   * or changed, only printed (M3-08). The Months tab closes and reopens months (M3-07).
   */
  import { tick, untrack } from 'svelte';
  import {
    getCashbook,
    getCashbookForm,
    type CashbookFormInfo,
    type CashbookInfo,
    type CashbookRequest,
  } from '../api/commands';
  import Button from '../components/Button.svelte';
  import DataTable from '../components/DataTable.svelte';
  import SelectField from '../components/SelectField.svelte';
  import Tabs from '../components/Tabs.svelte';
  import { messageOf, session } from '../session.svelte';
  import CashbookPrintout from './cashbook/CashbookPrintout.svelte';
  import MonthsTab from './cashbook/MonthsTab.svelte';

  const tabs = [
    { key: 'treasury', label: 'Cash in treasury' },
    { key: 'bank', label: 'Cash in bank' },
    { key: 'months', label: 'Months' },
  ];

  let form = $state<CashbookFormInfo | null>(null);
  let selected = $state('treasury');
  let monthId = $state(0);
  let accountId = $state(0);
  let book = $state<CashbookInfo | null>(null);
  let error = $state('');
  /** Counts the requests, so a slow answer never replaces a newer one. */
  let asked = 0;

  $effect(() => {
    untrack(
      () =>
        void (async () => {
          try {
            const next = await getCashbookForm();
            monthId = next.months[0]?.id ?? 0;
            accountId = next.accounts[0]?.id ?? 0;
            form = next;
          } catch (failure) {
            if (!session.handle(failure)) error = messageOf(failure);
          }
        })(),
    );
  });

  /** The book chosen above, or null while there is none to read. */
  const request = $derived.by((): CashbookRequest | null => {
    const bankAccountId = selected === 'bank' ? accountId : null;
    return selected === 'months' || monthId === 0 || bankAccountId === 0
      ? null
      : { monthId, bankAccountId };
  });

  $effect(() => {
    if (!request) {
      asked += 1;
      book = null;
      return;
    }
    void read(request);
  });

  async function read(request: CashbookRequest) {
    const mine = ++asked;
    // The old figures must not stay under the new choice.
    book = null;
    error = '';
    try {
      const next = await getCashbook(request);
      if (mine === asked) book = next;
    } catch (failure) {
      if (!session.handle(failure) && mine === asked) error = messageOf(failure);
    }
  }

  /** Reads the book again first, so the figures and the print date are current. */
  async function print() {
    if (!request) return;
    await read(request);
    await tick();
    if (book) window.print();
  }
</script>

<h1 id="page-title" tabindex="-1">Cashbook</h1>
<Tabs label="Cashbook" {tabs} bind:selected>
  {#snippet panel(key)}
    {#if form?.notReady}
      <p class="message warning">{form.notReady}</p>
    {:else if form && key === 'months'}
      <MonthsTab />
    {:else if form}
      <div class="choices">
        <SelectField label="Month" bind:value={monthId} options={form.months} />
        {#if key === 'bank' && form.accounts.length > 0}
          <SelectField label="Bank account" bind:value={accountId} options={form.accounts} />
        {/if}
      </div>
      <p class="intro">
        {#if key === 'treasury'}
          Computed from the opening balances, posted RCDs and deposits.
        {:else}
          Computed from the opening balances, posted deposits, bank credits and the checks issued.
          Bank charges are not recorded in the app yet, so this can differ from the bank statement.
        {/if}
      </p>
      {#if key === 'bank' && form.accounts.length === 0}
        <p class="message warning">
          There is no bank account yet. The Treasurer adds one on the Deposits page.
        </p>
      {/if}
    {/if}
    {#if error}
      <p class="message error" role="alert">{error}</p>
    {:else if book}
      <div class="state">
        <p>
          {book.closedOn
            ? `This month was closed on ${book.closedOn}.`
            : 'This month is open, so its figures may change.'}
        </p>
        <Button variant="secondary" onclick={print}>Print</Button>
      </div>
      {#if book.unreported}<p class="message warning">{book.unreported}</p>{/if}
      <dl>
        <div>
          <dt>Opening balance</dt>
          <dd>{book.opening}</dd>
        </div>
        <div>
          <dt>Total in</dt>
          <dd>{book.totalIn}</dd>
        </div>
        <div>
          <dt>Total out</dt>
          <dd>{book.totalOut}</dd>
        </div>
        <div>
          <dt>Closing balance</dt>
          <dd>{book.closing}</dd>
        </div>
      </dl>
      <DataTable
        caption={`${key === 'treasury' ? 'Cash in treasury' : 'Cash in bank'}, ${book.month}`}
        columns={[
          { key: 'date', label: 'Date' },
          { key: 'particulars', label: 'Particulars', wrap: true },
          { key: 'reference', label: 'Reference', wrap: true },
          { key: 'received', label: 'In', align: 'end' },
          { key: 'paid', label: 'Out', align: 'end' },
          { key: 'balance', label: 'Balance', align: 'end' },
        ]}
        rows={book.lines.map((line, index) => ({ ...line, key: String(index) }))}
        rowKey="key"
        empty="Nothing was posted in this month."
        maxHeight="28rem"
      />
      <CashbookPrintout {book} title={key === 'treasury' ? 'Cash in treasury' : 'Cash in bank'} />
    {:else if !form || (monthId !== 0 && (key === 'treasury' || (key === 'bank' && accountId !== 0)))}
      <p role="status">Loading the cashbook…</p>
    {/if}
  {/snippet}
</Tabs>

<style>
  .choices {
    display: grid;
    grid-template-columns: minmax(0, 14rem) minmax(0, 24rem);
    gap: 0 1rem;
  }
  .state {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem 1rem;
    margin-bottom: 0.75rem;
  }
  .state p {
    margin: 0;
  }
  .intro {
    margin-top: 0;
    color: var(--text-muted);
  }
  dl {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 0.75rem;
    margin: 0 0 1rem;
  }
  dl div {
    padding: 0.5rem 0.75rem;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
  }
  dt {
    color: var(--text-muted);
  }
  dd {
    margin: 0;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
  }
</style>
