<script lang="ts">
  /**
   * Closing and reopening months (M3-07, decision 0018). The Treasurer closes the next month and
   * the Administrator reopens the newest closed one, with a reason. Rust decides which month that
   * is, what stops a closing, and the balances it keeps.
   */
  import { untrack } from 'svelte';
  import {
    closeMonth,
    listMonths,
    previewCloseMonth,
    reopenMonth,
    type ClosePreviewInfo,
    type MonthInfo,
    type MonthsInfo,
  } from '../../api/commands';
  import Button from '../../components/Button.svelte';
  import ConfirmPost from '../../components/ConfirmPost.svelte';
  import DataTable from '../../components/DataTable.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import TextField from '../../components/TextField.svelte';
  import { notifyDataChanged } from '../../dashboard/refresh.svelte';
  import { messageOf, session } from '../../session.svelte';

  let info = $state<MonthsInfo | null>(null);
  let error = $state('');
  let notice = $state('');
  let busy = $state(false);

  /** What closing the chosen month would save. */
  let preview = $state<ClosePreviewInfo | null>(null);
  let closingId = 0;
  let confirming = $state(false);
  let closeError = $state('');

  let chosen = $state<MonthInfo | null>(null);
  let reopening = $state(false);
  let reason = $state('');
  let reopenError = $state('');

  const rows = $derived(
    (info?.months ?? []).map((month) => ({
      id: String(month.id),
      label: month.label,
      status: month.status,
      note: month.note,
    })),
  );
  const monthOf = (id: string) => info?.months.find((month) => String(month.id) === id);

  const summary = $derived(
    preview
      ? [
          ...preview.balances.map(({ label, amount }) => ({ label, value: amount })),
          { label: 'Treasurer', value: preview.treasurerName },
        ]
      : [],
  );
  const note = $derived(
    [
      ...(preview?.warnings ?? []).map((warning) => `${warning}.`),
      'These are the closing balances, and the next month opens with them. Nothing can then be posted, cancelled or changed in this month. Only the Administrator can reopen it.',
    ].join(' '),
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

  $effect(() => {
    untrack(
      () =>
        void run(async () => {
          info = await listMonths();
        }),
    );
  });

  function askClose(id: string) {
    notice = '';
    preview = null;
    void run(async () => {
      closingId = Number(id);
      preview = await previewCloseMonth({ id: closingId });
      closeError = '';
      confirming = preview.blocked.length === 0;
    });
  }

  async function close() {
    closeError = '';
    try {
      info = await closeMonth({ id: closingId });
    } catch (failure) {
      if (!session.handle(failure)) closeError = messageOf(failure);
      throw failure;
    }
    notice = `${preview?.month} was closed. You can print its cashbooks now.`;
    notifyDataChanged();
  }

  function askReopen(id: string) {
    notice = '';
    chosen = monthOf(id) ?? null;
    reason = '';
    reopenError = '';
    reopening = true;
  }

  function reopen(event: SubmitEvent) {
    event.preventDefault();
    const month = chosen;
    if (!month) return;
    void run(
      async () => {
        info = await reopenMonth({ id: month.id, reason });
        reopening = false;
        notice = `${month.label} was reopened. The Treasurer closes it again after the correction.`;
        notifyDataChanged();
      },
      (message) => (reopenError = message),
    );
  }
</script>

<p class="intro">
  The Treasurer closes each month in order, after it has ended. Only the Administrator can reopen a
  month, starting with the newest closed one.
</p>
{#if notice}<p class="message info" role="status">{notice}</p>{/if}
{#if error}<p class="message error" role="alert">{error}</p>{/if}
{#if preview && preview.blocked.length > 0}
  <div class="message warning" role="alert">
    <p class="blocked">{preview.month} can't be closed yet:</p>
    <ul>
      {#each preview.blocked as item (item)}<li>{item}.</li>{/each}
    </ul>
  </div>
{/if}

{#if info}
  <DataTable
    caption="Months"
    columns={[
      { key: 'label', label: 'Month' },
      { key: 'status', label: 'Status' },
      { key: 'note', label: 'Last closed or reopened', wrap: true },
    ]}
    {rows}
    rowKey="id"
    empty="There is no month yet."
    maxHeight="28rem"
  >
    {#snippet actions(row)}
      {#if monthOf(row.id)?.canClose}
        <Button variant="link" disabled={busy} onclick={() => askClose(row.id)}>
          Close<span class="visually-hidden"> {row.label}</span>
        </Button>
      {:else if monthOf(row.id)?.canReopen}
        <Button variant="link" disabled={busy} onclick={() => askReopen(row.id)}>
          Reopen<span class="visually-hidden"> {row.label}</span>
        </Button>
      {/if}
    {/snippet}
  </DataTable>
{:else if !error}
  <p role="status">Loading the months…</p>
{/if}

<ConfirmPost
  bind:open={confirming}
  title={`Close ${preview?.month ?? ''}?`}
  {summary}
  {note}
  action="Close the month"
  busyLabel="Closing…"
  onpost={close}
  error={closeError}
/>

<Dialog bind:open={reopening} title={`Reopen ${chosen?.label ?? ''}?`} {busy}>
  <form onsubmit={reopen} novalidate>
    <p>
      The Treasurer can then correct this month and must close it again. Print its cashbooks again
      after that. The reopening and its reason stay on record.
    </p>
    <TextField label="Reason" bind:value={reason} maxlength={200} autofocus />
    {#if reopenError}<p class="message error" role="alert">{reopenError}</p>{/if}
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={() => (reopening = false)}>
        Go back
      </Button>
      <Button type="submit" {busy} busyLabel="Reopening…">Reopen the month</Button>
    </div>
  </form>
</Dialog>

<style>
  .intro {
    margin-top: 0;
    color: var(--text-muted);
  }
  .blocked,
  ul {
    margin: 0;
  }
  .dialog-actions {
    justify-content: flex-end;
  }
</style>
