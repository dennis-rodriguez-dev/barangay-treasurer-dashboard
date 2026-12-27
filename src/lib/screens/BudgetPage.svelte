<script lang="ts">
  /**
   * The annual budget of a fiscal year (M5-03, decision 0020). The Treasurer drafts, posts and
   * cancels it; the Administrator reads it. Every figure comes from Rust.
   */
  import { tick, untrack } from 'svelte';
  import {
    getBudget,
    getBudgetEntry,
    getBudgetForm,
    startAnnualBudget,
    type BudgetDetailInfo,
    type BudgetFormInfo,
    type BudgetInfo,
  } from '../api/commands';
  import Button from '../components/Button.svelte';
  import DataTable from '../components/DataTable.svelte';
  import SelectField from '../components/SelectField.svelte';
  import { messageOf, session } from '../session.svelte';
  import BudgetDetail from './budget/BudgetDetail.svelte';
  import BudgetDraft from './budget/BudgetDraft.svelte';
  import BudgetItems from './budget/BudgetItems.svelte';
  import BudgetTotals from './budget/BudgetTotals.svelte';

  let form = $state<BudgetFormInfo | null>(null);
  let yearId = $state(0);
  let info = $state<BudgetInfo | null>(null);
  /** The budget opened from the list, or null while the year is shown. */
  let opened = $state<BudgetDetailInfo | null>(null);
  let openedMessage = $state('');
  let error = $state('');
  let notice = $state('');
  let busy = $state(false);
  let heading = $state<HTMLHeadingElement>();
  /** Counts the requests, so a slow answer never replaces a newer one. */
  let asked = 0;

  const year = $derived(form?.years.find(({ id }) => id === yearId)?.label ?? '');

  $effect(() => {
    untrack(
      () =>
        void (async () => {
          try {
            const next = await getBudgetForm();
            yearId = next.yearId;
            form = next;
            if (yearId !== 0) await load();
          } catch (failure) {
            if (!session.handle(failure)) error = messageOf(failure);
          }
        })(),
    );
  });

  async function load() {
    const mine = ++asked;
    // The old figures must not stay under the new year.
    info = null;
    error = '';
    try {
      const next = await getBudget({ fiscalYearId: yearId });
      if (mine === asked) info = next;
    } catch (failure) {
      if (!session.handle(failure) && mine === asked) error = messageOf(failure);
    }
  }

  function show(budget: BudgetDetailInfo, message = '') {
    notice = '';
    openedMessage = message;
    opened = budget;
  }

  async function open(ask: () => Promise<BudgetDetailInfo>) {
    if (busy) return;
    busy = true;
    error = '';
    try {
      show(await ask());
    } catch (failure) {
      if (!session.handle(failure)) error = messageOf(failure);
    } finally {
      busy = false;
    }
  }

  async function close(message = '') {
    opened = null;
    notice = message;
    await load();
    await tick();
    heading?.focus();
  }
</script>

<h1 id="page-title" tabindex="-1">Budget</h1>
{#if opened && form}
  {#key opened}
    {#if opened.entry.canEdit}
      <BudgetDraft
        draft={opened}
        {form}
        onclose={close}
        onposted={(posted) => show(posted, `The budget of ${posted.totals.total} was posted.`)}
      />
    {:else}
      <BudgetDetail
        budget={opened}
        message={openedMessage}
        onclose={() => close()}
        oncopied={(draft) => show(draft)}
      />
    {/if}
  {/key}
{:else}
  {#if notice}<p class="message info" role="status">{notice}</p>{/if}
  {#if error}<p class="message error" role="alert">{error}</p>{/if}
  {#if form?.notReady}<p class="message warning">{form.notReady}</p>{/if}
  {#if form && form.years.length > 0}
    <div class="year">
      <SelectField
        label="Fiscal year"
        bind:value={yearId}
        options={form.years}
        onchange={() => {
          notice = '';
          void load();
        }}
      />
    </div>
    {#if info}
      <h2 bind:this={heading} tabindex="-1">Budget for {year}: {info.totals.total}</h2>
      {#if info.canStart && !form.notReady}
        <div class="toolbar">
          <Button
            disabled={busy}
            onclick={() => open(() => startAnnualBudget({ fiscalYearId: yearId }))}
          >
            Start the annual budget
          </Button>
        </div>
      {/if}
      <BudgetItems
        caption={`Posted budget items, ${year}`}
        items={info.items}
        empty="No budget is posted for this year."
      />
      {#if info.items.length > 0}
        <BudgetTotals totals={info.totals} />
      {/if}
      {#if info.entries.length > 0}
        <div class="entries">
          <DataTable
            caption={`Annual budgets, ${year}`}
            columns={[
              { key: 'number', label: 'Ordinance number', wrap: true },
              { key: 'date', label: 'Ordinance date' },
              { key: 'items', label: 'Items', align: 'end' },
              { key: 'total', label: 'Total', align: 'end' },
              { key: 'status', label: 'Status' },
              { key: 'reason', label: 'Reason', wrap: true },
            ]}
            rows={info.entries.map((entry) => ({
              id: String(entry.id),
              number: entry.ordinanceNumber,
              date: entry.ordinanceDate,
              items: String(entry.itemCount),
              total: entry.total,
              status: entry.status,
              reason: entry.reason,
            }))}
            rowKey="id"
            maxHeight="20rem"
          >
            {#snippet actions(row)}
              <Button
                variant="link"
                disabled={busy}
                onclick={() => open(() => getBudgetEntry({ id: Number(row.id) }))}
              >
                Open<span class="visually-hidden"> {row.number}, {row.status}</span>
              </Button>
            {/snippet}
          </DataTable>
        </div>
      {/if}
    {:else if !error}
      <p role="status">Loading the budget…</p>
    {/if}
  {:else if !form && !error}
    <p role="status">Loading the budget…</p>
  {/if}
{/if}

<style>
  .year {
    max-width: 14rem;
  }
  .toolbar {
    margin-bottom: 1rem;
  }
  .entries {
    margin-top: 1rem;
  }
</style>
