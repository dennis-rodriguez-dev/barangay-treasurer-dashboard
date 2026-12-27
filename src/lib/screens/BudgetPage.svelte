<script lang="ts">
  /**
   * The budgets and the statement of a fiscal year (M5-03 to M5-06, decision 0020). The
   * Treasurer drafts, posts and cancels them and marks continuing items; the Administrator reads
   * them. Every figure comes from Rust.
   */
  import { tick, untrack } from 'svelte';
  import {
    getBudget,
    getBudgetEntry,
    getBudgetForm,
    setBudgetItemContinuing,
    startAnnualBudget,
    startSupplementalBudget,
    type BudgetDetailInfo,
    type BudgetFormInfo,
    type BudgetInfo,
    type BudgetItemInfo,
  } from '../api/commands';
  import Button from '../components/Button.svelte';
  import DataTable from '../components/DataTable.svelte';
  import SelectField from '../components/SelectField.svelte';
  import Tabs from '../components/Tabs.svelte';
  import { messageOf, session } from '../session.svelte';
  import BudgetDetail from './budget/BudgetDetail.svelte';
  import BudgetDraft from './budget/BudgetDraft.svelte';
  import BudgetEntries from './budget/BudgetEntries.svelte';
  import BudgetItems from './budget/BudgetItems.svelte';
  import BudgetTotals from './budget/BudgetTotals.svelte';
  import SaobTab from './budget/SaobTab.svelte';

  const tabs = [
    { key: 'budget', label: 'Budget' },
    { key: 'supplemental', label: 'Supplemental' },
    { key: 'saob', label: 'SAOB' },
  ];

  let selected = $state('budget');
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

  /** Marks a posted item or takes the mark away. The table stays, so the focus does too. */
  async function mark(item: BudgetItemInfo) {
    if (busy) return;
    busy = true;
    error = '';
    notice = '';
    const mine = ++asked;
    try {
      await setBudgetItemContinuing({ id: item.id, continuing: !item.continuing });
      const next = await getBudget({ fiscalYearId: yearId });
      if (mine !== asked) return;
      info = next;
      notice = item.continuing
        ? `${item.account} (${item.fund}) is no longer continuing. What is left at year end lapses.`
        : `${item.account} (${item.fund}) is continuing. What is left at year end carries over.`;
    } catch (failure) {
      if (!session.handle(failure) && mine === asked) error = messageOf(failure);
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
        current={info?.items ?? []}
        onclose={close}
        onposted={(posted) =>
          show(
            posted,
            posted.entry.supplemental
              ? 'The supplemental budget was posted.'
              : `The budget of ${posted.totals.total} was posted.`,
          )}
      />
    {:else}
      <BudgetDetail
        budget={opened}
        message={openedMessage}
        onclose={() => close()}
        oncopied={async (draft) => {
          // The draft shows what each item has now, without the cancelled budget.
          await load();
          show(draft);
        }}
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
      {@const budget = info}
      <Tabs label="Budget" {tabs} bind:selected>
        {#snippet panel(key)}
          {#if key === 'budget'}
            <h2 bind:this={heading} tabindex="-1">Budget for {year}: {budget.totals.total}</h2>
            {#if budget.canStart && !form?.notReady}
              <div class="toolbar">
                <Button
                  disabled={busy}
                  onclick={() => open(() => startAnnualBudget({ fiscalYearId: yearId }))}
                >
                  Start the annual budget
                </Button>
              </div>
            {/if}
            {#snippet marking(item: BudgetItemInfo)}
              <Button variant="link" onclick={() => mark(item)}>
                {item.continuing ? 'Remove mark' : 'Mark continuing'}<span class="visually-hidden">
                  {item.account}, {item.fund}
                </span>
              </Button>
            {/snippet}
            <BudgetItems
              caption={`Posted budget items, ${year}`}
              items={budget.items}
              empty="No budget is posted for this year."
              marks
              actions={budget.canMark && budget.items.length > 0 ? marking : undefined}
            />
            {#if budget.items.length > 0}
              <BudgetTotals totals={budget.totals} />
            {/if}
            {#if budget.continuing.length > 0}
              <div class="section">
                <DataTable
                  caption={`Continuing from earlier years: ${budget.continuingTotal}`}
                  columns={[
                    { key: 'year', label: 'Year' },
                    { key: 'classLabel', label: 'Class', wrap: true },
                    { key: 'account', label: 'Expense account', wrap: true },
                    { key: 'fund', label: 'Fund' },
                    { key: 'amount', label: 'Amount', align: 'end' },
                  ]}
                  rows={budget.continuing.map(({ year, item }) => ({
                    id: String(item.id),
                    year: String(year),
                    classLabel: item.classLabel,
                    account: item.account,
                    fund: item.fund,
                    amount: item.amount,
                  }))}
                  rowKey="id"
                  maxHeight="20rem"
                />
                <p class="note">These are not part of the {year} budget total above.</p>
              </div>
            {/if}
            {#if budget.entries.length > 0}
              <div class="section">
                <BudgetEntries
                  caption={`Annual budgets, ${year}`}
                  entries={budget.entries}
                  disabled={busy}
                  onopen={(id) => open(() => getBudgetEntry({ id }))}
                />
              </div>
            {/if}
          {:else if key === 'saob'}
            <SaobTab {yearId} />
          {:else}
            <h2 bind:this={heading} tabindex="-1">Supplemental budgets for {year}</h2>
            <p class="note">
              A later ordinance that changes the posted budget, from its date. The Budget tab shows
              each item with these changes included.
            </p>
            {#if budget.canStartSupplemental && !form?.notReady}
              <div class="toolbar">
                <Button
                  disabled={busy}
                  onclick={() => open(() => startSupplementalBudget({ fiscalYearId: yearId }))}
                >
                  Start a supplemental budget
                </Button>
              </div>
            {:else if budget.items.length === 0}
              <p class="message warning">Post the annual budget of {year} first.</p>
            {/if}
            <BudgetEntries
              caption={`Supplemental budgets, ${year}`}
              entries={budget.supplementals}
              supplemental
              disabled={busy}
              onopen={(id) => open(() => getBudgetEntry({ id }))}
            />
          {/if}
        {/snippet}
      </Tabs>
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
  .section {
    margin-top: 1rem;
  }
  .note {
    color: var(--text-muted);
  }
</style>
