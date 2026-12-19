<script lang="ts">
  import { untrack } from 'svelte';
  import { saveSignatories, type SettingsInfo } from '../../api/commands';
  import TextField from '../../components/TextField.svelte';
  import SaveRow from './SaveRow.svelte';
  import { Saving } from './saving.svelte';

  interface Props {
    settings: SettingsInfo;
    onsaved: (settings: SettingsInfo) => void;
  }

  // The form starts from the saved values and keeps what is typed.
  let { settings, onsaved }: Props = $props();

  const start = untrack(() => settings.signatories);
  let punongBarangayName = $state(start.punongBarangayName);
  let treasurerName = $state(start.treasurerName);
  const saving = new Saving();

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void saving.run(async () => {
      onsaved(await saveSignatories({ punongBarangayName, treasurerName }));
    }, 'Signatories saved.');
  }
</script>

<form class="tab-form" onsubmit={submit} novalidate>
  {#if !settings.profile}
    <p class="message info">Save the barangay profile first, then add the signatories.</p>
  {/if}
  <p class="hint">The names printed on reports and vouchers.</p>
  <TextField label="Punong Barangay" bind:value={punongBarangayName} maxlength={100} />
  <TextField label="Barangay Treasurer" bind:value={treasurerName} maxlength={100} />
  <SaveRow label="Save signatories" busy={saving.busy} saved={saving.saved} error={saving.error} />
</form>
