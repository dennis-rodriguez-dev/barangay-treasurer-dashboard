<script lang="ts">
  /**
   * Records a receipt, or corrects a wrongly typed one (M2-03, M2-04). Rust checks what was
   * typed and returns the total and any skipped numbers; only after that summary is confirmed
   * is anything saved. After a new receipt the form stays open for the next number.
   */
  import { untrack } from 'svelte';
  import {
    correctReceipt,
    getReceiptForm,
    postReceipt,
    previewReceipt,
    type ReceiptFormInfo,
    type ReceiptInfo,
    type ReceiptPreviewInfo,
    type ReceiptRequest,
  } from '../../api/commands';
  import Button from '../../components/Button.svelte';
  import ConfirmPost from '../../components/ConfirmPost.svelte';
  import DateField from '../../components/DateField.svelte';
  import PesoField from '../../components/PesoField.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import TextField from '../../components/TextField.svelte';
  import { notifyDataChanged } from '../../dashboard/refresh.svelte';
  import { messageOf, session } from '../../session.svelte';

  interface Props {
    form: ReceiptFormInfo;
    /** The entry to correct, or null for a new receipt. */
    correcting: ReceiptInfo | null;
    /** Called when a correction was saved. */
    oncorrected: (message: string) => void;
    onback: () => void;
  }

  let { form, correcting, oncorrected, onback }: Props = $props();

  interface Line {
    key: number;
    accountId: number;
    fundId: number;
    amount: string;
  }

  let nextKey = 1;
  // The form starts from the props once; it is recreated for each correction.
  let options = $state(untrack(() => form));
  let receipt = $state(untrack(() => (correcting ? { ...correcting.form } : blank(form))));
  let lines = $state<Line[]>(
    untrack(() =>
      correcting
        ? correcting.form.lines.map((line) => ({ key: nextKey++, ...line }))
        : [newLine(form)],
    ),
  );
  let reason = $state('');
  let notice = $state('');
  let error = $state('');
  let postError = $state('');
  let busy = $state(false);
  let preview = $state<ReceiptPreviewInfo | null>(null);
  let confirming = $state(false);
  /** Exactly what was previewed, so what is posted is what was confirmed. */
  let checked: ReceiptRequest | null = null;

  const booklets = $derived(
    correcting && !options.booklets.some((booklet) => booklet.id === correcting.form.bookletId)
      ? [
          { id: correcting.form.bookletId, label: `The booklet of ${correcting.number}` },
          ...options.booklets,
        ]
      : options.booklets,
  );

  const summary = $derived(
    preview
      ? [
          { label: 'Receipt', value: preview.number },
          { label: 'Date', value: preview.date },
          { label: 'Payor', value: preview.payor },
          { label: 'Paid by', value: preview.payment },
          ...preview.lines.map((line, index) => ({
            label: `Line ${index + 1}`,
            value: `${line.label}: ${line.amount}`,
          })),
          { label: 'Total', value: preview.total },
          ...(preview.skipped
            ? [
                {
                  label: 'Skipped numbers',
                  value: `${preview.skipped}. Check the booklet. They stay listed as missing until you record or cancel them.`,
                },
              ]
            : []),
          ...(correcting ? [{ label: 'Reason', value: reason }] : []),
        ]
      : [],
  );

  function newLine(from: ReceiptFormInfo): Line {
    return { key: nextKey++, accountId: 0, fundId: from.defaultFundId ?? 0, amount: '' };
  }

  function blank(from: ReceiptFormInfo, date = from.today, bookletId = 0): ReceiptRequest {
    const booklet =
      from.booklets.find((item) => item.id === bookletId) ?? from.booklets[0] ?? undefined;
    return {
      bookletId: booklet?.id ?? 0,
      number: booklet?.next ?? '',
      date,
      payor: '',
      paymentMode: 'cash',
      checkBank: '',
      checkNumber: '',
      checkDate: '',
      lines: [],
    };
  }

  function bookletChanged() {
    const booklet = options.booklets.find((item) => item.id === receipt.bookletId);
    receipt.number = booklet?.next ?? '';
  }

  async function check(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    error = '';
    notice = '';
    postError = '';
    const request: ReceiptRequest = {
      ...$state.snapshot(receipt),
      lines: lines.map(({ accountId, fundId, amount }) => ({ accountId, fundId, amount })),
    };
    try {
      preview = await previewReceipt({ receipt: request, replaces: correcting?.id ?? null });
      if (correcting && !reason.trim()) {
        error = 'Type the reason for the correction.';
        return;
      }
      checked = request;
      confirming = true;
    } catch (failure) {
      if (!session.handle(failure)) error = messageOf(failure);
    } finally {
      busy = false;
    }
  }

  async function post() {
    if (!checked || !preview) return;
    postError = '';
    const allowSkipped = preview.skipped !== '';
    try {
      if (correcting) {
        await correctReceipt({ id: correcting.id, receipt: checked, reason, allowSkipped });
      } else {
        await postReceipt({ receipt: checked, allowSkipped });
      }
    } catch (failure) {
      if (!session.handle(failure)) postError = messageOf(failure);
      throw failure;
    }
    notifyDataChanged();
    if (correcting) {
      oncorrected(`Receipt ${preview.number} was corrected.`);
      return;
    }
    notice = `Receipt ${preview.number} was recorded: ${preview.total}.`;
    await startNext(checked);
  }

  /** Clears the form for the next receipt, on the same date and booklet. */
  async function startNext(posted: ReceiptRequest) {
    try {
      options = await getReceiptForm();
    } catch (failure) {
      // The receipt is saved; leave the form rather than offer its number again.
      if (!session.handle(failure)) onback();
      return;
    }
    receipt = blank(options, posted.date, posted.bookletId);
    lines = [newLine(options)];
  }
</script>

<h2>{correcting ? `Correct receipt ${correcting.number}` : 'Record a receipt'}</h2>
{#if correcting}
  <p class="intro">
    For a good paper receipt that was typed wrongly here. The wrong entry is kept and marked as
    replaced. If the paper receipt itself is void, go back and cancel it instead.
  </p>
{/if}
{#if notice}<p class="message info" role="status">{notice}</p>{/if}
{#if options.notReady && !correcting}
  <p class="message warning">{options.notReady}</p>
  <Button variant="secondary" onclick={onback}>Back to the list</Button>
{:else}
  <form onsubmit={check} novalidate>
    <div class="row">
      <SelectField
        label="Booklet"
        bind:value={receipt.bookletId}
        options={booklets}
        onchange={bookletChanged}
      />
      <TextField
        label="Receipt number"
        bind:value={receipt.number}
        inputmode="numeric"
        maxlength={9}
        autofocus
      />
      <DateField label="Date" bind:value={receipt.date} max={options.today} />
    </div>
    <div class="row">
      <TextField label="Payor" bind:value={receipt.payor} maxlength={100} />
      <fieldset>
        <legend>Paid by</legend>
        <label><input type="radio" value="cash" bind:group={receipt.paymentMode} /> Cash</label>
        <label><input type="radio" value="check" bind:group={receipt.paymentMode} /> Check</label>
      </fieldset>
    </div>
    {#if receipt.paymentMode === 'check'}
      <div class="row">
        <TextField label="Bank" bind:value={receipt.checkBank} maxlength={100} />
        <TextField label="Check number" bind:value={receipt.checkNumber} maxlength={20} />
        <DateField label="Check date" bind:value={receipt.checkDate} max={options.today} />
      </div>
    {/if}
    {#each lines as line, index (line.key)}
      <div class="line" role="group" aria-label={`Line ${index + 1}`}>
        <SelectField
          label="Collected for"
          bind:value={line.accountId}
          options={options.accounts}
          placeholder="Choose an income account"
        />
        <SelectField label="Fund" bind:value={line.fundId} options={options.funds} />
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
    {#if lines.length < options.maxLines}
      <Button variant="link" onclick={() => lines.push(newLine(options))}>Add another line</Button>
    {/if}
    {#if correcting}
      <TextField
        label="Reason for the correction"
        bind:value={reason}
        maxlength={200}
        hint="For example: amount typed as 50 instead of 500."
      />
    {/if}
    {#if error}<p class="message error" role="alert">{error}</p>{/if}
    <div class="form-actions">
      <Button type="submit" {busy} busyLabel="Checking…">Check and continue</Button>
      <Button variant="secondary" disabled={busy} onclick={onback}>Back to the list</Button>
    </div>
  </form>
{/if}

<ConfirmPost
  bind:open={confirming}
  title={correcting ? 'Save this correction?' : 'Post this official receipt?'}
  {summary}
  onpost={post}
  error={postError}
/>

<style>
  .intro {
    color: var(--text-muted);
  }
  form {
    max-width: 60rem;
  }
  .row,
  .line {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0 1rem;
    align-items: start;
  }
  .line {
    grid-template-columns: minmax(0, 2fr) minmax(0, 1.5fr) minmax(0, 1fr) 4.5rem;
    align-items: center;
  }
  fieldset {
    display: flex;
    gap: 1.25rem;
    margin: 0;
    padding: 0;
    border: none;
  }
  legend {
    padding: 0;
    margin-bottom: 0.5rem;
    font-weight: 600;
  }
</style>
