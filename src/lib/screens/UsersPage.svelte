<script lang="ts">
  /**
   * Users (Administrator, M1-13, decision 0011). Only the Administrator and Treasurer roles can
   * be given. Rust makes every temporary password and recovery code, decides what may be done to
   * each account and refuses anything else; this page decides nothing. A secret is shown once and
   * cleared when its dialog closes.
   */
  import {
    changeUserRole,
    createUser,
    deactivateUser,
    listUsers,
    resetUserPassword,
    type UserChangeResult,
    type UserInfo,
    type UsersInfo,
  } from '../api/commands';
  import Button from '../components/Button.svelte';
  import DataTable from '../components/DataTable.svelte';
  import Dialog from '../components/Dialog.svelte';
  import TextField from '../components/TextField.svelte';
  import { messageOf, session } from '../session.svelte';

  let info = $state<UsersInfo | null>(null);
  let loadError = $state('');
  let notice = $state('');
  let busy = $state(false);

  /** Which dialog is open, and for which account. */
  let dialog = $state<'add' | 'role' | 'reset' | 'deactivate' | null>(null);
  let target = $state<UserInfo | null>(null);
  let username = $state('');
  let fullName = $state('');
  let role = $state('treasurer');
  let formError = $state('');

  /** The one-time secrets from the last change, cleared when their dialog closes. */
  let secrets = $state<UserChangeResult | null>(null);

  const columns = [
    { key: 'username' as const, label: 'Username', wrap: true },
    { key: 'fullName' as const, label: 'Full name', wrap: true },
    { key: 'role' as const, label: 'Role' },
    { key: 'status' as const, label: 'Status', wrap: true },
  ];

  const rows = $derived(
    (info?.users ?? []).map((user) => ({
      id: String(user.id),
      username: user.isYou ? `${user.username} (you)` : user.username,
      fullName: user.fullName,
      role: user.roleName,
      status: user.status,
    })),
  );

  function userOf(id: string): UserInfo | undefined {
    return info?.users.find((user) => String(user.id) === id);
  }

  async function load() {
    try {
      info = await listUsers();
    } catch (failure) {
      if (!session.handle(failure)) loadError = messageOf(failure);
    }
  }

  $effect(() => {
    void load();
  });

  function open(kind: 'add' | 'role' | 'reset' | 'deactivate', user: UserInfo | null) {
    target = user;
    username = '';
    fullName = '';
    role = user?.role === 'administrator' ? 'administrator' : 'treasurer';
    formError = '';
    notice = '';
    dialog = kind;
  }

  function closeDialog() {
    dialog = null;
  }

  /** The dialogs' `open` binding: closing one (Esc or a button) closes it here too. */
  function closeWhenFalse(open: boolean) {
    if (!open) dialog = null;
  }

  /** Runs one change; a refusal stays in the open dialog. */
  async function run(change: () => Promise<void>) {
    if (busy) return;
    busy = true;
    formError = '';
    try {
      await change();
    } catch (failure) {
      if (!session.handle(failure)) formError = messageOf(failure);
    } finally {
      busy = false;
    }
  }

  function showSecrets(result: UserChangeResult) {
    info = result.users;
    dialog = null;
    if (result.temporaryPassword || result.recoveryCode) {
      secrets = result;
    }
  }

  function add(event: SubmitEvent) {
    event.preventDefault();
    void run(async () => {
      const result = await createUser({ username, fullName, role });
      notice = `The account ${result.username} was added.`;
      showSecrets(result);
    });
  }

  function saveRole(event: SubmitEvent) {
    event.preventDefault();
    const user = target;
    if (!user) return;
    void run(async () => {
      const result = await changeUserRole({ id: user.id, role });
      notice = `The role of ${result.username} was saved.`;
      showSecrets(result);
    });
  }

  function reset() {
    const user = target;
    if (!user) return;
    void run(async () => {
      const result = await resetUserPassword({ id: user.id });
      notice = `The password of ${result.username} was reset. No other record was changed.`;
      showSecrets(result);
    });
  }

  function deactivate() {
    const user = target;
    if (!user) return;
    void run(async () => {
      info = await deactivateUser({ id: user.id });
      notice = `The account ${user.username} was deactivated.`;
      dialog = null;
    });
  }
</script>

<h1 id="page-title" tabindex="-1">Users</h1>
{#if loadError}
  <p class="message error" role="alert">{loadError}</p>
{:else if !info}
  <p role="status">Loading the accounts…</p>
{:else}
  <p class="intro">
    Accounts are Administrator or Treasurer accounts. Reset a forgotten Treasurer password here; an
    Administrator uses their printed recovery code. Accounts are never deleted.
  </p>
  {#if notice}<p class="message info" role="status">{notice}</p>{/if}
  <div class="toolbar">
    <Button onclick={() => open('add', null)}>Add user</Button>
  </div>
  <DataTable caption="Accounts" {columns} {rows} rowKey="id" maxHeight="28rem">
    {#snippet actions(row)}
      {@const user = userOf(row.id)}
      {#if user}
        {#if user.canResetPassword}
          <Button variant="link" onclick={() => open('reset', user)}>
            Reset password<span class="visually-hidden"> of {user.username}</span>
          </Button>
        {/if}
        {#if user.canChangeRole}
          <Button variant="link" onclick={() => open('role', user)}>
            Change role<span class="visually-hidden"> of {user.username}</span>
          </Button>
        {/if}
        {#if user.canDeactivate}
          <Button variant="link" onclick={() => open('deactivate', user)}>
            Deactivate<span class="visually-hidden"> {user.username}</span>
          </Button>
        {/if}
      {/if}
    {/snippet}
  </DataTable>
{/if}

{#snippet roleSelect()}
  <label class="pick">
    <span>Role</span>
    <select bind:value={role}>
      {#each info?.roles ?? [] as option (option.key)}
        <option value={option.key}>{option.name}</option>
      {/each}
    </select>
  </label>
{/snippet}

<Dialog bind:open={() => dialog === 'add', closeWhenFalse} title="Add user" {busy}>
  <form onsubmit={add} novalidate>
    <TextField label="Username" bind:value={username} maxlength={32} autofocus />
    <TextField label="Full name" bind:value={fullName} maxlength={100} />
    {@render roleSelect()}
    <p class="hint">The app makes a temporary password, shown once after the account is added.</p>
    {#if formError}<p class="message error" role="alert">{formError}</p>{/if}
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={closeDialog}>Cancel</Button>
      <Button type="submit" {busy} busyLabel="Adding…">Add user</Button>
    </div>
  </form>
</Dialog>

<Dialog
  bind:open={() => dialog === 'role', closeWhenFalse}
  title={`Change the role of ${target?.username ?? ''}`}
  {busy}
>
  <form onsubmit={saveRole} novalidate>
    {@render roleSelect()}
    {#if formError}<p class="message error" role="alert">{formError}</p>{/if}
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={closeDialog}>Cancel</Button>
      <Button type="submit" {busy} busyLabel="Saving…">Save role</Button>
    </div>
  </form>
</Dialog>

<Dialog
  bind:open={() => dialog === 'reset', closeWhenFalse}
  title={`Reset the password of ${target?.username ?? ''}?`}
  {busy}
>
  <p>
    The current password stops working and the account is signed out. The app makes a temporary
    password that must be changed at the next login. No financial record is changed.
  </p>
  {#if formError}<p class="message error" role="alert">{formError}</p>{/if}
  <div class="form-actions dialog-actions">
    <Button variant="secondary" disabled={busy} onclick={closeDialog} autofocus>Go back</Button>
    <Button {busy} busyLabel="Resetting…" onclick={reset}>Reset password</Button>
  </div>
</Dialog>

<Dialog
  bind:open={() => dialog === 'deactivate', closeWhenFalse}
  title={`Deactivate ${target?.username ?? ''}?`}
  {busy}
>
  <p>
    The account can no longer log in and is signed out now. It stays in the list and in the audit
    log.
  </p>
  {#if formError}<p class="message error" role="alert">{formError}</p>{/if}
  <div class="form-actions dialog-actions">
    <Button variant="secondary" disabled={busy} onclick={closeDialog} autofocus>Go back</Button>
    <Button {busy} busyLabel="Deactivating…" onclick={deactivate}>Deactivate</Button>
  </div>
</Dialog>

<Dialog
  bind:open={() => secrets !== null, (open) => !open && (secrets = null)}
  title={`Hand these over to ${secrets?.username ?? ''}`}
>
  {#if secrets?.temporaryPassword}
    <p>
      Temporary password, shown only now. Give it in person; it must be changed at the first login.
    </p>
    <p class="secret" aria-label="Temporary password">{secrets.temporaryPassword}</p>
  {/if}
  {#if secrets?.recoveryCode}
    <p>
      Administrator recovery code, shown only now. Print or write it down, seal it and give it to
      the Punong Barangay for safekeeping.
    </p>
    <p class="secret" aria-label="Recovery code">{secrets.recoveryCode}</p>
  {/if}
  <div class="form-actions dialog-actions">
    <Button onclick={() => (secrets = null)} autofocus>Done</Button>
  </div>
</Dialog>

<style>
  .intro,
  .hint {
    color: var(--text-muted);
  }
  .toolbar {
    display: flex;
    gap: 0.75rem;
    margin-bottom: 1rem;
  }
  .pick {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    margin-bottom: 0.9rem;
    font-weight: 600;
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
  .secret {
    font-family: var(--mono);
    font-size: 1.25rem;
    letter-spacing: 0.08em;
    overflow-wrap: anywhere;
  }
  .dialog-actions {
    justify-content: flex-end;
  }
</style>
