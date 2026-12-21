<script lang="ts">
  /**
   * Chart of accounts (Treasurer, decisions 0011 and 0013): a flat list of income and expense
   * codes. Rust searches, checks every field, offers the classes and decides whether a code can
   * still change; this page computes nothing. The bundled standard list is provisional.
   */
  import { untrack } from 'svelte';
  import {
    createAccount,
    listAccounts,
    loadAccountSeed,
    setAccountActive,
    updateAccount,
    type AccountInfo,
    type AccountsInfo,
  } from '../api/commands';
  import Button from '../components/Button.svelte';
  import DataTable from '../components/DataTable.svelte';
  import Dialog from '../components/Dialog.svelte';
  import TextField from '../components/TextField.svelte';
  import { notifyDataChanged } from '../dashboard/refresh.svelte';
  import { messageOf, session } from '../session.svelte';

  let info = $state<AccountsInfo | null>(null);
  let loadError = $state('');
  let notice = $state('');
  let actionError = $state('');
  let busy = $state(false);
  let query = $state('');
  let searched = $state('');

  let dialogOpen = $state(false);
  let editing = $state<AccountInfo | null>(null);
  let code = $state('');
  let title = $state('');
  let accountClass = $state('');
  let formError = $state('');

  const columns = [
    { key: 'code' as const, label: 'Code' },
    { key: 'title' as const, label: 'Title', wrap: true },
    { key: 'classLabel' as const, label: 'Class' },
    { key: 'status' as const, label: 'Status' },
  ];

  const rows = $derived(
    (info?.accounts ?? []).map((account) => ({
      id: String(account.id),
      code: account.code,
      title: account.title,
      classLabel: account.classLabel,
      status: account.status,
    })),
  );

  function accountOf(id: string): AccountInfo | undefined {
    return info?.accounts.find((account) => String(account.id) === id);
  }

  function failed(failure: unknown, show: (message: string) => void) {
    if (!session.handle(failure)) {
      show(messageOf(failure));
    }
  }

  async function refresh() {
    info = await listAccounts({ query: searched });
  }

  // Load once when the page opens; later searches call refresh() themselves.
  $effect(() => {
    untrack(() =>
      refresh().catch((failure) => failed(failure, (message) => (loadError = message))),
    );
  });

  async function search(event: SubmitEvent) {
    event.preventDefault();
    searched = query;
    actionError = '';
    try {
      await refresh();
    } catch (failure) {
      failed(failure, (message) => (actionError = message));
    }
  }

  async function loadSeed() {
    if (busy) return;
    busy = true;
    actionError = '';
    try {
      const result = await loadAccountSeed();
      await refresh();
      notice =
        result.added === 0
          ? 'Every account of the standard list is already here. Nothing was changed.'
          : `${result.added} account(s) of the provisional standard list were added.`;
      notifyDataChanged();
    } catch (failure) {
      failed(failure, (message) => (actionError = message));
    } finally {
      busy = false;
    }
  }

  function openForm(account: AccountInfo | null) {
    editing = account;
    code = account?.code ?? '';
    title = account?.title ?? '';
    accountClass = account?.accountClass ?? info?.classes[0]?.key ?? '';
    formError = '';
    dialogOpen = true;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    formError = '';
    try {
      if (editing) {
        await updateAccount({ id: editing.id, code, title, accountClass });
      } else {
        await createAccount({ code, title, accountClass });
      }
      notice = `Account ${code.trim().toUpperCase()} was ${editing ? 'saved' : 'added'}.`;
      dialogOpen = false;
      await refresh();
      notifyDataChanged();
    } catch (failure) {
      failed(failure, (message) => (formError = message));
    } finally {
      busy = false;
    }
  }

  async function toggle(account: AccountInfo) {
    if (busy) return;
    busy = true;
    actionError = '';
    try {
      await setAccountActive({ id: account.id, active: !account.active });
      await refresh();
      notice = `Account ${account.code} was ${account.active ? 'deactivated' : 'reactivated'}.`;
      notifyDataChanged();
    } catch (failure) {
      failed(failure, (message) => (actionError = message));
    } finally {
      busy = false;
    }
  }
</script>

<h1 id="page-title" tabindex="-1">Chart of accounts</h1>
{#if loadError}
  <p class="message error" role="alert">{loadError}</p>
{:else if !info}
  <p role="status">Loading the accounts…</p>
{:else}
  <p class="intro">
    A flat list of income and expense codes. The standard list is provisional until an accountant
    reviews it; add, rename or deactivate accounts as needed.
  </p>
  {#if notice}<p class="message info" role="status">{notice}</p>{/if}
  {#if actionError}<p class="message error" role="alert">{actionError}</p>{/if}
  <div class="toolbar">
    <form class="search" role="search" onsubmit={search}>
      <TextField label="Search by code or title" bind:value={query} maxlength={150} />
      <Button type="submit" variant="secondary">Search</Button>
    </form>
    {#if info.seedMissing > 0}
      <Button onclick={loadSeed} {busy} busyLabel="Loading…">Load standard account list</Button>
    {/if}
    <Button variant={info.seedMissing > 0 ? 'secondary' : 'primary'} onclick={() => openForm(null)}>
      Add account
    </Button>
  </div>
  <DataTable
    caption={searched.trim()
      ? `Accounts matching “${searched.trim()}”: ${info.accounts.length} of ${info.total}`
      : `Accounts: ${info.total}`}
    {columns}
    {rows}
    rowKey="id"
    empty={info.total === 0
      ? 'No accounts yet. Load the standard account list to start.'
      : 'No account matches the search.'}
    maxHeight="26rem"
  >
    {#snippet actions(row)}
      {@const account = accountOf(row.id)}
      {#if account}
        <Button variant="link" onclick={() => openForm(account)}>
          Edit<span class="visually-hidden"> {account.code}</span>
        </Button>
        <Button variant="link" disabled={busy} onclick={() => toggle(account)}>
          {account.active ? 'Deactivate' : 'Reactivate'}<span class="visually-hidden">
            {account.code}
          </span>
        </Button>
      {/if}
    {/snippet}
  </DataTable>
{/if}

<Dialog
  bind:open={dialogOpen}
  title={editing ? `Edit account ${editing.code}` : 'Add account'}
  {busy}
>
  <form onsubmit={save} novalidate>
    {#if editing?.used}
      <p class="fixed">
        <strong>Code: {editing.code} ({editing.classLabel})</strong><br />
        <small>This account is used in other records, so its code and class cannot change.</small>
      </p>
    {:else}
      <TextField
        label="Code"
        bind:value={code}
        maxlength={20}
        autofocus
        hint="Letters, digits, - and ., for example 5-02-030."
      />
      <label class="pick">
        <span>Class</span>
        <select bind:value={accountClass}>
          {#each info?.classes ?? [] as option (option.key)}
            <option value={option.key}>{option.label}</option>
          {/each}
        </select>
      </label>
    {/if}
    <TextField
      label="Title"
      bind:value={title}
      maxlength={150}
      autofocus={editing?.used ?? false}
    />
    {#if formError}<p class="message error" role="alert">{formError}</p>{/if}
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={() => (dialogOpen = false)}>
        Cancel
      </Button>
      <Button type="submit" {busy} busyLabel="Saving…">
        {editing ? 'Save account' : 'Add account'}
      </Button>
    </div>
  </form>
</Dialog>

<style>
  .intro {
    color: var(--text-muted);
  }
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem 1rem;
    align-items: end;
    margin-bottom: 1rem;
  }
  .search {
    display: flex;
    gap: 0.5rem;
    align-items: end;
  }
  .search :global(.field) {
    margin-bottom: 0;
  }
  .fixed small {
    color: var(--text-muted);
  }
  .pick {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    margin-bottom: 0.9rem;
    font-weight: 600;
  }
  .dialog-actions {
    justify-content: flex-end;
  }
  select {
    min-height: 2.25rem;
    padding: 0.3rem 0.5rem;
    border: 1px solid #9ca3af;
    border-radius: var(--radius);
    font: inherit;
    font-weight: 400;
    background: var(--surface);
  }
</style>
