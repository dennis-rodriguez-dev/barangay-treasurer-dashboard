<script lang="ts">
  /**
   * The barangay's bank accounts (M3-01). Rust decides whether an account's bank and number can
   * still change. An account is deactivated, never deleted.
   */
  import {
    createBankAccount,
    listBankAccounts,
    setBankAccountActive,
    updateBankAccount,
    type BankAccountInfo,
    type BankAccountsInfo,
  } from '../../api/commands';
  import Button from '../../components/Button.svelte';
  import DataTable from '../../components/DataTable.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import TextField from '../../components/TextField.svelte';
  import { notifyDataChanged } from '../../dashboard/refresh.svelte';
  import { messageOf, session } from '../../session.svelte';

  let info = $state<BankAccountsInfo | null>(null);
  let error = $state('');
  let notice = $state('');
  let busy = $state(false);

  let dialogOpen = $state(false);
  let editing = $state<BankAccountInfo | null>(null);
  let bankName = $state('');
  let branch = $state('');
  let accountName = $state('');
  let accountNumber = $state('');
  let formError = $state('');

  const rows = $derived(
    (info?.accounts ?? []).map((account) => ({
      id: String(account.id),
      bankName: account.bankName,
      branch: account.branch || '—',
      accountName: account.accountName,
      accountNumber: account.accountNumber,
      status: account.status,
    })),
  );

  /** Runs one command at a time; `show` gets a refusal's message. */
  async function run(action: () => Promise<void>, show: (message: string) => void) {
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
    void (async () => {
      try {
        info = await listBankAccounts();
      } catch (failure) {
        if (!session.handle(failure)) error = messageOf(failure);
      }
    })();
  });

  function openForm(account: BankAccountInfo | null) {
    editing = account;
    bankName = account?.bankName ?? '';
    branch = account?.branch ?? '';
    accountName = account?.accountName ?? '';
    accountNumber = account?.accountNumber ?? '';
    formError = '';
    dialogOpen = true;
  }

  function save(event: SubmitEvent) {
    event.preventDefault();
    const details = { bankName, branch, accountName, accountNumber };
    void run(
      async () => {
        info = editing
          ? await updateBankAccount({ id: editing.id, ...details })
          : await createBankAccount(details);
        notice = editing ? 'The bank account was saved.' : 'The bank account was added.';
        dialogOpen = false;
        notifyDataChanged();
      },
      (message) => (formError = message),
    );
  }

  function toggle(account: BankAccountInfo) {
    void run(
      async () => {
        info = await setBankAccountActive({ id: account.id, active: !account.active });
        notice = `Account ${account.accountNumber} was ${account.active ? 'deactivated' : 'reactivated'}.`;
        notifyDataChanged();
      },
      (message) => (error = message),
    );
  }
</script>

{#if notice}<p class="message info" role="status">{notice}</p>{/if}
{#if error}<p class="message error" role="alert">{error}</p>{/if}
{#if !info}
  {#if !error}<p role="status">Loading the bank accounts…</p>{/if}
{:else}
  <p class="intro">
    The barangay's own bank accounts. Once an account has an opening balance or a deposit, its bank
    and number can't change.
  </p>
  <div class="toolbar"><Button onclick={() => openForm(null)}>Add bank account</Button></div>
  <DataTable
    caption="Bank accounts"
    columns={[
      { key: 'bankName', label: 'Bank', wrap: true },
      { key: 'branch', label: 'Branch', wrap: true },
      { key: 'accountName', label: 'Account name', wrap: true },
      { key: 'accountNumber', label: 'Account number' },
      { key: 'status', label: 'Status' },
    ]}
    {rows}
    rowKey="id"
    empty="No bank accounts yet. Add the ones the barangay uses."
    maxHeight="24rem"
  >
    {#snippet actions(row)}
      {@const account = info?.accounts.find((item) => String(item.id) === row.id)}
      {#if account}
        <Button variant="link" onclick={() => openForm(account)}>
          Edit<span class="visually-hidden"> {account.accountNumber}</span>
        </Button>
        <Button variant="link" disabled={busy} onclick={() => toggle(account)}>
          {account.active ? 'Deactivate' : 'Reactivate'}<span class="visually-hidden">
            {account.accountNumber}
          </span>
        </Button>
      {/if}
    {/snippet}
  </DataTable>
{/if}

<Dialog bind:open={dialogOpen} title={editing ? 'Edit bank account' : 'Add bank account'} {busy}>
  <form onsubmit={save} novalidate>
    {#if editing?.used}
      <p>
        <strong>{editing.bankName} {editing.accountNumber}</strong><br />
        <small class="intro">This account is used, so its bank and number can't change.</small>
      </p>
    {:else}
      <TextField label="Bank" bind:value={bankName} maxlength={100} autofocus />
      <TextField
        label="Account number"
        bind:value={accountNumber}
        maxlength={40}
        hint="Letters, digits and - only."
      />
    {/if}
    <TextField
      label="Account name"
      bind:value={accountName}
      maxlength={100}
      autofocus={editing?.used ?? false}
    />
    <TextField label="Branch" bind:value={branch} maxlength={100} hint="Optional." />
    {#if formError}<p class="message error" role="alert">{formError}</p>{/if}
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={() => (dialogOpen = false)}>
        Go back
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
    margin-bottom: 1rem;
  }
  .dialog-actions {
    justify-content: flex-end;
  }
</style>
