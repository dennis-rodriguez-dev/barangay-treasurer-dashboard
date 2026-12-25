<script lang="ts">
  /**
   * Official receipt booklets (M2-02). Rust refuses overlapping ranges, works out the next,
   * missing and remaining numbers, and decides whether a booklet can still change.
   */
  import {
    createOrBooklet,
    listOrBooklets,
    updateOrBooklet,
    type BookletInfo,
    type BookletsInfo,
  } from '../../api/commands';
  import Button from '../../components/Button.svelte';
  import DataTable from '../../components/DataTable.svelte';
  import DateField from '../../components/DateField.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import TextField from '../../components/TextField.svelte';
  import { notifyDataChanged } from '../../dashboard/refresh.svelte';
  import { messageOf, session } from '../../session.svelte';

  let info = $state<BookletsInfo | null>(null);
  let loadError = $state('');
  let notice = $state('');
  let busy = $state(false);

  let dialogOpen = $state(false);
  let editing = $state<BookletInfo | null>(null);
  let series = $state('');
  let first = $state('');
  let last = $state('');
  let next = $state('');
  let receivedOn = $state('');
  let formError = $state('');

  const columns = [
    { key: 'range' as const, label: 'Numbers', wrap: true },
    { key: 'receivedOn' as const, label: 'Received' },
    { key: 'next' as const, label: 'Next' },
    { key: 'remaining' as const, label: 'Left', align: 'end' as const },
    { key: 'missing' as const, label: 'Missing', wrap: true },
    { key: 'status' as const, label: 'Status' },
  ];

  const rows = $derived(
    (info?.booklets ?? []).map((booklet) => ({
      id: String(booklet.id),
      range: booklet.range,
      receivedOn: booklet.receivedOn,
      next: booklet.nextNumber || '—',
      remaining: booklet.remaining,
      missing: booklet.missing || '—',
      status: booklet.status,
    })),
  );

  $effect(() => {
    void (async () => {
      try {
        info = await listOrBooklets();
      } catch (failure) {
        if (!session.handle(failure)) loadError = messageOf(failure);
      }
    })();
  });

  function openForm(booklet: BookletInfo | null) {
    editing = booklet;
    series = booklet?.series ?? '';
    first = booklet?.first ?? '';
    last = booklet?.last ?? '';
    next = booklet && booklet.start !== booklet.first ? booklet.start : '';
    receivedOn = booklet?.receivedOn ?? info?.today ?? '';
    formError = '';
    dialogOpen = true;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    formError = '';
    const details = { series, first, last, next, receivedOn };
    try {
      info = editing
        ? await updateOrBooklet({ id: editing.id, ...details })
        : await createOrBooklet(details);
      notice = editing ? 'The booklet was saved.' : 'The booklet was registered.';
      dialogOpen = false;
      notifyDataChanged();
    } catch (failure) {
      if (!session.handle(failure)) formError = messageOf(failure);
    } finally {
      busy = false;
    }
  }
</script>

{#if loadError}
  <p class="message error" role="alert">{loadError}</p>
{:else if !info}
  <p role="status">Loading the booklets…</p>
{:else}
  <p class="intro">
    Register each booklet of official receipts when you receive it. Once a receipt is recorded, its
    numbers can't change.
  </p>
  {#if notice}<p class="message info" role="status">{notice}</p>{/if}
  <div class="toolbar"><Button onclick={() => openForm(null)}>Register booklet</Button></div>
  <DataTable
    caption="Official receipt booklets"
    {columns}
    {rows}
    rowKey="id"
    empty="No booklets yet. Register the one you are using now."
    maxHeight="24rem"
  >
    {#snippet actions(row)}
      {@const booklet = info?.booklets.find((item) => String(item.id) === row.id)}
      {#if booklet && !booklet.used}
        <Button variant="link" onclick={() => openForm(booklet)}>
          Edit<span class="visually-hidden"> {booklet.range}</span>
        </Button>
      {:else}
        <span class="intro">Fixed</span>
      {/if}
    {/snippet}
  </DataTable>
{/if}

<Dialog bind:open={dialogOpen} title={editing ? 'Edit booklet' : 'Register booklet'} {busy}>
  <form onsubmit={save} novalidate>
    <div class="pair">
      <TextField
        label="First number"
        bind:value={first}
        inputmode="numeric"
        maxlength={9}
        autofocus
        hint="As printed, with its zeros."
      />
      <TextField label="Last number" bind:value={last} inputmode="numeric" maxlength={9} />
    </div>
    <TextField
      label="Next unused number"
      bind:value={next}
      inputmode="numeric"
      maxlength={9}
      hint="Only if some receipts were used before this app. Leave blank for a new booklet."
    />
    <div class="pair">
      <TextField
        label="Series letters"
        bind:value={series}
        maxlength={5}
        hint="Only if printed on the receipt."
      />
      <DateField label="Date received" bind:value={receivedOn} max={info?.today} />
    </div>
    {#if formError}<p class="message error" role="alert">{formError}</p>{/if}
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={() => (dialogOpen = false)}>
        Go back
      </Button>
      <Button type="submit" {busy} busyLabel="Saving…">
        {editing ? 'Save booklet' : 'Register'}
      </Button>
    </div>
  </form>
</Dialog>

<style>
  .intro {
    color: var(--text-muted);
  }
  .toolbar {
    margin-bottom: 1rem;
  }
  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0 1rem;
  }
  .dialog-actions {
    justify-content: flex-end;
  }
</style>
