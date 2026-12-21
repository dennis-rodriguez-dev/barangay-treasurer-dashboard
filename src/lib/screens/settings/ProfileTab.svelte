<script lang="ts">
  import { untrack } from 'svelte';
  import { saveBarangayProfile, type SettingsInfo } from '../../api/commands';
  import TextField from '../../components/TextField.svelte';
  import SaveRow from './SaveRow.svelte';
  import { Saving } from './saving.svelte';

  interface Props {
    settings: SettingsInfo;
    onsaved: (settings: SettingsInfo) => void;
  }

  // The form starts from the saved values and keeps what is typed.
  let { settings, onsaved }: Props = $props();

  const start = untrack(() => settings.profile);
  let barangayName = $state(start?.barangayName ?? '');
  let municipality = $state(start?.municipality ?? '');
  let province = $state(start?.province ?? '');
  let region = $state(start?.region ?? '');
  let address = $state(start?.address ?? '');
  let contact = $state(start?.contact ?? '');
  const saving = new Saving();

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void saving.run(async () => {
      onsaved(
        await saveBarangayProfile({
          barangayName,
          municipality,
          province,
          region,
          address,
          contact,
        }),
      );
    }, 'Barangay profile saved.');
  }
</script>

<form class="tab-form" onsubmit={submit} novalidate>
  {#if !settings.profile}
    <p class="message info">
      The barangay profile is not set up yet. Its name appears at the top of every screen.
    </p>
  {/if}
  <TextField label="Barangay name" bind:value={barangayName} required maxlength={100} />
  <TextField label="City or municipality" bind:value={municipality} required maxlength={100} />
  <TextField label="Province" bind:value={province} required maxlength={100} />
  <TextField label="Region" bind:value={region} required maxlength={100} />
  <TextField label="Address (optional)" bind:value={address} maxlength={200} />
  <TextField label="Contact number or email (optional)" bind:value={contact} maxlength={100} />
  <SaveRow
    label="Save barangay profile"
    busy={saving.busy}
    saved={saving.saved}
    error={saving.error}
  />
</form>
