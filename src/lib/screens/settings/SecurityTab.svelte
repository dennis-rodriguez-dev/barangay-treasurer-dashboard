<script lang="ts">
  import { untrack } from 'svelte';
  import { saveSecuritySettings, type SecuritySettingsInfo } from '../../api/commands';
  import TextField from '../../components/TextField.svelte';
  import SaveRow from './SaveRow.svelte';
  import { Saving } from './saving.svelte';

  interface Props {
    security: SecuritySettingsInfo;
    onsaved: (security: SecuritySettingsInfo) => void;
  }

  // The form starts from the saved values and keeps what is typed.
  let { security, onsaved }: Props = $props();

  let autoLockMinutes = $state(untrack(() => String(security.autoLockMinutes)));
  const saving = new Saving();

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void saving.run(async () => {
      onsaved(await saveSecuritySettings({ autoLockMinutes }));
    }, 'Saved. The new time applies from the next sign-in.');
  }
</script>

<form class="tab-form" onsubmit={submit} novalidate>
  <TextField
    label="Lock the screen after this many minutes without activity"
    bind:value={autoLockMinutes}
    inputmode="numeric"
    maxlength={2}
    hint="From {security.minAutoLockMinutes} to {security.maxAutoLockMinutes} minutes. A new time applies from the next sign-in; open sessions keep theirs."
  />
  <p class="fixed">
    After {security.lockoutAttempts} wrong passwords in a row, the account is locked for
    {security.lockoutMinutes} minutes. This rule is fixed.
  </p>
  <SaveRow
    label="Save security settings"
    busy={saving.busy}
    saved={saving.saved}
    error={saving.error}
  />
</form>

<style>
  .fixed {
    color: var(--text-muted);
  }
</style>
