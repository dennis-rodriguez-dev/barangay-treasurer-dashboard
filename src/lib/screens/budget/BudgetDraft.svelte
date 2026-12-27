<script lang="ts">
  /**
   * The draft of an annual or supplemental budget (M5-02, M5-04, decision 0020). Each item is saved as it is added, so
   * the automatic lock loses nothing. A draft counts nowhere until it is posted. Rust checks
   * every rule and adds up the items.
   */
  import { tick, untrack } from 'svelte';
  import {
    discardBudgetDraft,
    postBudget,
    previewBudget,
    removeBudgetItem,
    saveBudgetItem,
    saveBudgetOrdinance,
    type BudgetDetailInfo,
    type BudgetFormInfo,
    type BudgetItemInfo,
  } from '../../api/commands';
  import Button from '../../components/Button.svelte';
  import ConfirmPost from '../../components/ConfirmPost.svelte';
  import DateField from '../../components/DateField.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import PesoField from '../../components/PesoField.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import TextField from '../../components/TextField.svelte';
  import { notifyDataChanged } from '../../dashboard/refresh.svelte';
  import { messageOf, session } from '../../session.svelte';
  import BudgetItems from './BudgetItems.svelte';
  import BudgetTotals from './BudgetTotals.svelte';

  interface Props {
    /** The draft to start with; the screen keeps its own copy as it changes. */
    draft: BudgetDetailInfo;
    form: BudgetFormInfo;
    /** The year's posted items, which a supplemental budget changes. */
    current: BudgetItemInfo[];
    /** Back to the year's budget, with a message to show there. */
    onclose: (message?: string) => void;
    onposted: (posted: BudgetDetailInfo) => void;
  }

  let { draft, form, current, onclose, onposted }: Props = $props();

  let detail = $state(untrack(() => draft));
  let number = $state(untrack(() => draft.entry.ordinanceNumber));
  let date = $state(untrack(() => draft.entry.ordinanceDate));
  /** The source's position in the form's list, from 1; 0 is none. */
  let sourceNumber = $state(untrack(() => positionOf(form.sources, draft.entry.fundingSource)));
  let error = $state('');
  let notice = $state('');
  let busy = $state(false);

  /** The item being typed. `itemId` is the one being changed, or null for a new one. */
  let itemId = $state<number | null>(null);
  /** The class's position in the form's list, from 1; 0 is none. */
  let classNumber = $state(0);
  let accountId = $state(0);
  let fundId = $state(untrack(() => form.defaultFundId ?? 0));
  let amount = $state('');
  /** 1 adds the amount to the item, 2 takes it out. */
  let change = $state(1);
  let itemError = $state('');
  let itemForm = $state<HTMLFormElement>();

  let preview = $state<BudgetDetailInfo | null>(null);
  let confirming = $state(false);
  let postError = $state('');
  let discarding = $state(false);
  let discardError = $state('');
  let heading = $state<HTMLHeadingElement>();

  const id = $derived(detail.entry.id);
  const supplemental = $derived(detail.entry.supplemental);
  const name = $derived(
    `${supplemental ? 'Supplemental' : 'Annual'} budget for ${detail.entry.year}`,
  );
  const sources = $derived(form.sources.map(({ label }, index) => ({ id: index + 1, label })));
  /** The posted item that the typed account and fund change, if there is one. */
  const changed = $derived(
    current.find((item) => item.accountId === accountId && item.fundId === fundId),
  );
  const classes = $derived(form.classes.map(({ label }, index) => ({ id: index + 1, label })));
  const summary = $derived(
    preview
      ? [
          { label: 'Fiscal year', value: String(preview.entry.year) },
          { label: 'Ordinance number', value: preview.entry.ordinanceNumber },
          { label: 'Ordinance date', value: preview.entry.ordinanceDate },
          ...(supplemental ? [{ label: 'Money from', value: preview.entry.fundingLabel }] : []),
          { label: 'Items', value: String(preview.entry.itemCount) },
          ...[...preview.totals.classes, ...preview.totals.funds].map(({ label, amount }) => ({
            label,
            value: amount,
          })),
          ...(supplemental
            ? [
                { label: 'Added', value: preview.totals.added },
                { label: 'Taken out', value: preview.totals.reduced },
                { label: 'Change in the total budget', value: preview.totals.total },
              ]
            : [{ label: 'Total', value: preview.totals.total }]),
        ]
      : [],
  );

  $effect(() => heading?.focus());

  function positionOf(list: { key: string }[], key: string): number {
    return list.findIndex((option) => option.key === key) + 1;
  }

  /** An item keeps the class it has in the posted budget. */
  function takeClass() {
    if (supplemental && changed) classNumber = positionOf(form.classes, changed.expenseClass);
  }

  /** Runs one command at a time; `show` gets a refusal's message. */
  async function run(
    action: () => Promise<void>,
    show: (message: string) => void = (message) => (error = message),
  ) {
    if (busy) return;
    busy = true;
    notice = '';
    show('');
    try {
      await action();
    } catch (failure) {
      if (!session.handle(failure)) show(messageOf(failure));
    } finally {
      busy = false;
    }
  }

  /** Saves the ordinance if it was changed on this screen. */
  async function keepOrdinance() {
    const { ordinanceNumber, ordinanceDate } = detail.entry;
    const fundingSource = form.sources[sourceNumber - 1]?.key ?? '';
    if (
      number === ordinanceNumber &&
      date === ordinanceDate &&
      fundingSource === detail.entry.fundingSource
    ) {
      return;
    }
    detail = await saveBudgetOrdinance({
      id,
      ordinanceNumber: number,
      ordinanceDate: date,
      fundingSource,
    });
    number = detail.entry.ordinanceNumber;
    date = detail.entry.ordinanceDate;
  }

  function saveOrdinance(event: SubmitEvent) {
    event.preventDefault();
    void run(async () => {
      await keepOrdinance();
      notice = 'The ordinance was saved in the draft.';
    });
  }

  function clearItem() {
    itemId = null;
    accountId = 0;
    amount = '';
    change = 1;
    itemError = '';
  }

  /** Puts the cursor on the account, ready for the next item. */
  async function focusAccount() {
    await tick();
    itemForm?.querySelectorAll('select')[1]?.focus();
  }

  function saveItem(event: SubmitEvent) {
    event.preventDefault();
    void run(
      async () => {
        const expenseClass = form.classes[classNumber - 1]?.key ?? '';
        detail = await saveBudgetItem({
          id,
          itemId,
          accountId,
          fundId,
          expenseClass,
          amount,
          reduces: change === 2,
        });
        notice = itemId === null ? 'The item was added.' : 'The item was changed.';
        clearItem();
      },
      (message) => (itemError = message),
    ).then(() => {
      if (notice) void focusAccount();
    });
  }

  function editItem(item: BudgetItemInfo) {
    notice = '';
    itemError = '';
    itemId = item.id;
    classNumber = positionOf(form.classes, item.expenseClass);
    accountId = item.accountId;
    fundId = item.fundId;
    amount = item.amount.replace(/[-₱]/g, '');
    change = item.reduces ? 2 : 1;
    void focusAccount();
  }

  function removeItem(item: BudgetItemInfo) {
    void run(async () => {
      detail = await removeBudgetItem({ id, itemId: item.id });
      if (itemId === item.id) clearItem();
      notice = `${item.account} (${item.fund}) was removed.`;
    }).then(() => {
      if (notice) void focusAccount();
    });
  }

  function check() {
    postError = '';
    void run(async () => {
      if (itemId !== null || accountId !== 0 || amount !== '') {
        error = 'An item is typed but not saved. Add it or clear it first.';
        return;
      }
      await keepOrdinance();
      preview = await previewBudget({ id });
      confirming = true;
    });
  }

  async function post() {
    postError = '';
    try {
      const posted = await postBudget({ id });
      notifyDataChanged();
      onposted(posted);
    } catch (failure) {
      if (!session.handle(failure)) postError = messageOf(failure);
      throw failure;
    }
  }

  function leave() {
    void run(async () => {
      await keepOrdinance();
      onclose();
    });
  }

  function discard() {
    void run(
      async () => {
        await discardBudgetDraft({ id });
        discarding = false;
        onclose('The draft was discarded.');
      },
      (message) => (discardError = message),
    );
  }
</script>

<h2 bind:this={heading} tabindex="-1">{name}: draft</h2>
<p class="intro">
  A draft counts nowhere until it is posted. Each item is saved as you add it, so you can stop and
  come back later.
  {#if supplemental}
    It changes the budget from its ordinance date. Savings and realignment move money between items,
    so what is added must equal what is taken out.
  {/if}
</p>
{#if notice}<p class="message info" role="status">{notice}</p>{/if}
{#if error}<p class="message error" role="alert">{error}</p>{/if}

<form
  class="ordinance"
  class:supplemental
  aria-label="Ordinance"
  onsubmit={saveOrdinance}
  novalidate
>
  <TextField label="Ordinance number" bind:value={number} maxlength={40} />
  <DateField label="Ordinance date" bind:value={date} max={form.today} />
  {#if supplemental}
    <SelectField
      label="Money from"
      bind:value={sourceNumber}
      options={sources}
      placeholder="Choose a source"
    />
  {/if}
  <div class="button">
    <Button type="submit" variant="secondary" disabled={busy}>Save ordinance</Button>
  </div>
</form>

<form
  class="item"
  aria-label={itemId === null ? 'Add an item' : 'Change an item'}
  bind:this={itemForm}
  onsubmit={saveItem}
  novalidate
>
  <h3>{itemId === null ? 'Add an item' : 'Change an item'}</h3>
  <div class="fields" class:supplemental>
    <SelectField
      label="Class"
      bind:value={classNumber}
      options={classes}
      placeholder="Choose a class"
    />
    <SelectField
      label="Expense account"
      bind:value={accountId}
      options={form.accounts}
      placeholder="Choose an expense account"
      onchange={takeClass}
    />
    <SelectField label="Fund" bind:value={fundId} options={form.funds} onchange={takeClass} />
    {#if supplemental}
      <SelectField
        label="Change"
        bind:value={change}
        options={[
          { id: 1, label: 'Add' },
          { id: 2, label: 'Take out' },
        ]}
      />
    {/if}
    <PesoField label="Amount" bind:value={amount} />
  </div>
  {#if supplemental && accountId !== 0}
    <p class="intro">
      {changed
        ? `This item has ${changed.amount} in the posted budget.`
        : 'This item is not in the posted budget yet.'}
    </p>
  {/if}
  {#if itemError}<p class="message error" role="alert">{itemError}</p>{/if}
  <div class="toolbar">
    <Button type="submit" variant="secondary" disabled={busy}>
      {itemId === null ? 'Add item' : 'Save item'}
    </Button>
    <Button variant="secondary" disabled={busy} onclick={clearItem}>Clear</Button>
  </div>
</form>

<BudgetItems caption="Items in this draft" items={detail.items} empty="No items yet.">
  {#snippet actions(item)}
    <Button variant="link" disabled={busy} onclick={() => editItem(item)}>
      Edit<span class="visually-hidden"> {item.account}, {item.fund}</span>
    </Button>
    <Button variant="link" disabled={busy} onclick={() => removeItem(item)}>
      Remove<span class="visually-hidden"> {item.account}, {item.fund}</span>
    </Button>
  {/snippet}
</BudgetItems>
{#if detail.items.length > 0}
  <BudgetTotals totals={detail.totals} />
{/if}
{#if supplemental}
  <p class="total">
    Added: <strong>{detail.totals.added}</strong> · Taken out:
    <strong>{detail.totals.reduced}</strong> · Change in the total budget:
    <strong>{detail.totals.total}</strong>
  </p>
{:else}
  <p class="total">Total of the draft: <strong>{detail.totals.total}</strong></p>
{/if}

<div class="toolbar">
  <Button {busy} busyLabel="Checking…" onclick={check}>Check and continue</Button>
  <Button variant="secondary" disabled={busy} onclick={leave}>Back to the budget</Button>
  <Button
    variant="secondary"
    disabled={busy}
    onclick={() => {
      discardError = '';
      discarding = true;
    }}
  >
    Discard draft
  </Button>
</div>

<ConfirmPost
  bind:open={confirming}
  title={`Post the ${name.charAt(0).toLowerCase()}${name.slice(1)}?`}
  {summary}
  onpost={post}
  error={postError}
/>

<Dialog bind:open={discarding} title="Discard this draft?" {busy}>
  <p>Its {detail.entry.itemCount} items are removed. This can't be undone.</p>
  {#if discardError}<p class="message error" role="alert">{discardError}</p>{/if}
  {#snippet actions()}
    <Button variant="secondary" disabled={busy} onclick={() => (discarding = false)} autofocus>
      Go back
    </Button>
    <Button {busy} busyLabel="Discarding…" onclick={discard}>Discard draft</Button>
  {/snippet}
</Dialog>

<style>
  .intro {
    color: var(--text-muted);
  }
  .ordinance,
  .fields {
    display: grid;
    gap: 0 1rem;
  }
  .ordinance {
    grid-template-columns: minmax(0, 18rem) minmax(0, 12rem) auto;
  }
  .ordinance.supplemental {
    grid-template-columns: repeat(3, minmax(0, 14rem)) auto;
  }
  .fields.supplemental {
    grid-template-columns: repeat(auto-fit, minmax(11rem, 1fr));
  }
  /* Level with the fields, below their labels. */
  .button {
    padding-top: 1.75rem;
  }
  .fields {
    grid-template-columns: minmax(0, 3fr) minmax(0, 4fr) minmax(0, 3fr) minmax(0, 2fr);
  }
  .item {
    margin-bottom: 1rem;
    padding: 0.75rem 1rem 0;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
  }
  h3 {
    margin: 0 0 0.5rem;
    font-size: 1rem;
  }
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    margin-bottom: 1rem;
  }
  .total {
    margin: 1rem 0;
    font-variant-numeric: tabular-nums;
  }
</style>
