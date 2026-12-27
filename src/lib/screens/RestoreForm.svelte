<script lang="ts">
  /**
   * Restore a backup (M4-05, M4-06, decision 0019), used on the Backup page by an Administrator
   * and, without a login, in the setup wizard and on the database error screen. Three steps:
   * choose the file, check it with its password, confirm. Rust does every check, keeps the
   * current records first, and refuses a restore that was not checked and confirmed.
   */
  import { onDestroy } from 'svelte';
  import {
    checkRestoreFile,
    chooseRestoreFile,
    restoreBackup,
    type RestorePreview,
    type RestoreWay,
  } from '../api/commands';
  import Button from '../components/Button.svelte';
  import ConfirmPost, { type SummaryLine } from '../components/ConfirmPost.svelte';
  import PasswordField from '../components/PasswordField.svelte';
  import { messageOf, session } from '../session.svelte';

  let { way }: { way: RestoreWay } = $props();

  let file = $state<string | null>(null);
  let password = $state('');
  let preview = $state<RestorePreview | null>(null);
  let confirming = $state(false);
  let error = $state('');
  let choosing = $state(false);
  let checking = $state(false);

  onDestroy(() => {
    password = '';
  });

  const summary = $derived<SummaryLine[]>(
    preview
      ? [
          {
            label: 'Barangay',
            value: [preview.barangayName, preview.place].filter(Boolean).join(', '),
          },
          { label: 'Newest record', value: preview.newestRecord },
          { label: 'Backup file', value: preview.fileName },
        ]
      : [],
  );
  const note = $derived(
    (preview?.keptIn
      ? `The records on this computer now will be replaced. They are kept in ${preview.keptIn} first. `
      : '') +
      'Anything recorded after the newest record above will not be in the app. Usernames and passwords go back to what they were then, and everyone must log in again.',
  );

  function show(failure: unknown) {
    if (!session.handle(failure)) error = messageOf(failure);
  }

  async function choose() {
    error = '';
    choosing = true;
    try {
      file = (await chooseRestoreFile(way)).file;
    } catch (failure) {
      show(failure);
    } finally {
      choosing = false;
    }
  }

  async function check(event: SubmitEvent) {
    event.preventDefault();
    if (checking || choosing) return;
    error = '';
    if (!file) {
      error = 'Choose the backup file first.';
      return;
    }
    if (!password) {
      error = 'Enter the backup password of this file.';
      return;
    }
    const typed = password;
    password = '';
    checking = true;
    try {
      preview = await checkRestoreFile(way, { password: typed });
      confirming = true;
    } catch (failure) {
      show(failure);
    } finally {
      checking = false;
    }
  }

  async function restore() {
    try {
      const { kept } = await restoreBackup(way, { confirmed: true });
      await session.restored(kept);
    } catch (failure) {
      // A refused restore needs a new check, so the dialog closes and the reason is shown here.
      show(failure);
    }
  }
</script>

{#if error}<p class="message error" role="alert">{error}</p>{/if}
<form onsubmit={check} novalidate>
  <div class="file">
    <Button variant="secondary" busy={choosing} busyLabel="Choosing…" onclick={choose}>
      Choose backup file…
    </Button>
    <span class="path">{file ?? 'No file chosen yet'}</span>
  </div>
  <PasswordField
    label="Password of the backup file"
    bind:value={password}
    autocomplete="new-password"
    hint="The backup password typed when this file was made, not a login password."
  />
  <div class="form-actions">
    <Button type="submit" busy={checking} disabled={choosing} busyLabel="Checking…">
      Check the backup
    </Button>
  </div>
</form>

<ConfirmPost
  bind:open={confirming}
  title="Restore this backup?"
  {summary}
  {note}
  action="Restore this backup"
  busyLabel="Restoring…"
  onpost={restore}
/>

<style>
  .file {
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
