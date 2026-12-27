<script lang="ts">
  /**
   * Backup (Administrator and Treasurer, decision 0019). Rust opens the folder window, keeps the
   * folder, checks the password and writes the file; this page only shows what it returns. The
   * password is asked for twice because nobody can recover it. Restoring is shown to the
   * Administrator only; Rust refuses it for anyone else.
   */
  import {
    chooseBackupFolder,
    createBackup,
    getBackupInfo,
    type BackupInfo,
  } from '../api/commands';
  import Button from '../components/Button.svelte';
  import PasswordField from '../components/PasswordField.svelte';
  import { notifyDataChanged } from '../dashboard/refresh.svelte';
  import { messageOf, session } from '../session.svelte';
  import RestoreForm from './RestoreForm.svelte';

  let info = $state<BackupInfo | null>(null);
  let loadError = $state('');
  let error = $state('');
  let confirmError = $state('');
  let saved = $state('');
  let password = $state('');
  let confirm = $state('');
  let choosing = $state(false);
  let saving = $state(false);

  async function load() {
    try {
      info = await getBackupInfo();
    } catch (failure) {
      if (!session.handle(failure)) loadError = messageOf(failure);
    }
  }

  $effect(() => {
    void load();
  });

  async function choose() {
    choosing = true;
    saved = '';
    error = '';
    try {
      info = await chooseBackupFolder();
    } catch (failure) {
      if (!session.handle(failure)) error = messageOf(failure);
    } finally {
      choosing = false;
    }
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (saving || choosing) return;
    error = '';
    confirmError = '';
    saved = '';
    if (!info?.folder) {
      error = 'Choose a folder for the backup first.';
      return;
    }
    if (!password) {
      error = 'Enter a backup password.';
      return;
    }
    if (password !== confirm) {
      confirmError = 'The two backup passwords are not the same.';
      confirm = '';
      return;
    }
    const typed = password;
    password = '';
    confirm = '';
    saving = true;
    try {
      const result = await createBackup({ password: typed });
      info = result.info;
      saved = result.fileName;
      notifyDataChanged();
    } catch (failure) {
      if (!session.handle(failure)) error = messageOf(failure);
    } finally {
      saving = false;
    }
  }
</script>

<h1 id="page-title" tabindex="-1">Backup</h1>
{#if loadError}
  <p class="message error" role="alert">{loadError}</p>
{:else if !info}
  <p role="status">Loading…</p>
{:else}
  <div class="narrow">
    <p>
      A backup is one encrypted file with every record. Save it on a USB drive and keep the drive
      away from this computer.
    </p>
    <p>Last backup: <strong>{info.lastBackup}</strong></p>
    {#if error}<p class="message error" role="alert">{error}</p>{/if}
    {#if saved}
      <p class="message info" role="status">
        Backup saved and checked: <strong class="path">{saved}</strong> in
        <span class="path">{info.folder}</span>. Remove the USB drive safely before you unplug it.
      </p>
    {/if}
    <form onsubmit={save} novalidate>
      <div class="folder">
        <Button variant="secondary" busy={choosing} busyLabel="Choosing…" onclick={choose}>
          Choose folder…
        </Button>
        <span class="path">{info.folder ?? 'No folder chosen yet'}</span>
      </div>
      <p class="message warning">
        Write the backup password down and keep it safe. <strong>Nobody can recover it</strong>, and
        without it this backup cannot be opened.
      </p>
      <PasswordField
        label="Backup password"
        bind:value={password}
        autocomplete="new-password"
        hint={`At least ${info.minPasswordChars} characters. Don't use your login password.`}
      />
      <PasswordField
        label="Type the backup password again"
        bind:value={confirm}
        autocomplete="new-password"
        error={confirmError}
      />
      <div class="form-actions">
        <Button type="submit" busy={saving} disabled={choosing} busyLabel="Backing up…">
          Back up now
        </Button>
      </div>
    </form>
    {#if session.info?.permissions.includes('backup.restore')}
      <h2 class="restore">Restore a backup</h2>
      <p>
        Replaces every record on this computer with the records in a backup file. The records here
        now are kept, not deleted.
      </p>
      <RestoreForm way="signedIn" />
    {/if}
  </div>
{/if}

<style>
  .narrow {
    max-width: 36rem;
  }
  .restore {
    margin-top: 2.5rem;
  }
  .folder {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: center;
    margin-bottom: 1rem;
  }
  .path {
    overflow-wrap: anywhere;
  }
</style>
