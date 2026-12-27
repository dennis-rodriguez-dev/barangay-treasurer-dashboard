<script lang="ts">
  /**
   * A posted or cancelled annual or supplemental budget (M5-03, M5-04). It is never edited or deleted, only cancelled
   * with a reason, and a cancelled one can be the start of a new draft.
   */
  import { tick, untrack } from 'svelte';
  import { cancelBudget, copyCancelledBudget, type BudgetDetailInfo } from '../../api/commands';
  import Button from '../../components/Button.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import TextField from '../../components/TextField.svelte';
  import { notifyDataChanged } from '../../dashboard/refresh.svelte';
  import { messageOf, session } from '../../session.svelte';
  import BudgetItems from './BudgetItems.svelte';
  import BudgetTotals from './BudgetTotals.svelte';

  interface Props {
    budget: BudgetDetailInfo;
    /** Shown above the budget at first, for example that it was posted. */
    message: string;
    onclose: () => void;
    /** Opens the draft made from this budget. */
    oncopied: (draft: BudgetDetailInfo) => void;
  }

  let { budget, message, onclose, oncopied }: Props = $props();

  let detail = $state(untrack(() => budget));
  let notice = $state(untrack(() => message));
  let error = $state('');
  let busy = $state(false);
  let cancelling = $state(false);
  let reason = $state('');
  let cancelError = $state('');
  let heading = $state<HTMLHeadingElement>();

  const entry = $derived(detail.entry);
  const kind = $derived(entry.supplemental ? 'supplemental' : 'annual');

  $effect(() => heading?.focus());

  async function copy() {
    if (busy) return;
    busy = true;
    error = '';
    try {
      oncopied(await copyCancelledBudget({ id: entry.id }));
    } catch (failure) {
      if (!session.handle(failure)) error = messageOf(failure);
    } finally {
      busy = false;
    }
  }

  async function cancel(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    cancelError = '';
    try {
      detail = await cancelBudget({ id: entry.id, reason });
      cancelling = false;
      notice = 'The budget was cancelled. It no longer counts.';
      notifyDataChanged();
      await tick();
      heading?.focus();
    } catch (failure) {
      if (!session.handle(failure)) cancelError = messageOf(failure);
    } finally {
      busy = false;
    }
  }
</script>

<h2 bind:this={heading} tabindex="-1">
  {entry.supplemental ? 'Supplemental' : 'Annual'} budget for {entry.year}: {entry.status}
</h2>
{#if notice}<p class="message info" role="status">{notice}</p>{/if}
{#if error}<p class="message error" role="alert">{error}</p>{/if}
{#if entry.reason}
  <p class="message warning">Cancelled. Reason: {entry.reason}</p>
{/if}
<div class="toolbar">
  <Button variant="secondary" disabled={busy} onclick={onclose}>Back to the budget</Button>
  {#if entry.canCancel}
    <Button
      variant="secondary"
      disabled={busy}
      onclick={() => {
        reason = '';
        cancelError = '';
        cancelling = true;
      }}
    >
      Cancel this budget
    </Button>
  {/if}
  {#if entry.canCopy}
    <Button variant="secondary" disabled={busy} onclick={copy}>Start again from this one</Button>
  {/if}
</div>
<p>
  {entry.ordinanceNumber || 'No ordinance number yet'} · {entry.ordinanceDate || 'No date yet'} ·
  {#if entry.supplemental}
    {entry.fundingLabel} · Added: <strong>{detail.totals.added}</strong> · Taken out:
    <strong>{detail.totals.reduced}</strong> · Change in the total budget:
  {/if}
  <strong>{detail.totals.total}</strong>
</p>
<BudgetItems caption="Budget items" items={detail.items} empty="No items yet." />
{#if detail.items.length > 0}
  <BudgetTotals totals={detail.totals} />
{/if}

<Dialog bind:open={cancelling} title={`Cancel the ${kind} budget for ${entry.year}?`} {busy}>
  <form onsubmit={cancel} novalidate>
    <p>It no longer counts. You can start a new draft from it afterwards. This can't be undone.</p>
    <TextField label="Reason" bind:value={reason} maxlength={200} autofocus />
    {#if cancelError}<p class="message error" role="alert">{cancelError}</p>{/if}
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={() => (cancelling = false)}>
        Go back
      </Button>
      <Button type="submit" {busy} busyLabel="Cancelling…">Cancel budget</Button>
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
  .dialog-actions {
    justify-content: flex-end;
  }
</style>
