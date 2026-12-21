<script lang="ts">
  import { untrack } from 'svelte';
  import { saveNumbering, type SettingsInfo } from '../../api/commands';
  import TextField from '../../components/TextField.svelte';
  import SaveRow from './SaveRow.svelte';
  import { Saving } from './saving.svelte';

  interface Props {
    settings: SettingsInfo;
    onsaved: (settings: SettingsInfo) => void;
  }

  // The form starts from the saved values and keeps what is typed.
  let { settings, onsaved }: Props = $props();

  const start = untrack(() => ({ rcd: settings.rcdNumbering, dv: settings.dvNumbering }));
  let rcdPattern = $state(start.rcd.pattern);
  let rcdSerialDigits = $state(String(start.rcd.serialDigits));
  let dvPattern = $state(start.dv.pattern);
  let dvSerialDigits = $state(String(start.dv.serialDigits));
  const saving = new Saving();

  const tokens = 'Use {YYYY} (year), {MM} (month) and {SERIAL}, with letters, digits, - and /.';

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void saving.run(async () => {
      onsaved(await saveNumbering({ rcdPattern, rcdSerialDigits, dvPattern, dvSerialDigits }));
    }, 'Number formats saved.');
  }
</script>

<form class="tab-form" onsubmit={submit} novalidate>
  <p class="message warning">
    Provisional. These number formats are placeholders until an accountant reviews them. No numbers
    are issued yet. The serial starts again at 1 each fiscal year.
  </p>
  <fieldset>
    <legend>Report of collections and deposits (RCD)</legend>
    <TextField label="RCD number format" bind:value={rcdPattern} maxlength={40} hint={tokens} />
    <TextField
      label="RCD serial digits"
      bind:value={rcdSerialDigits}
      inputmode="numeric"
      maxlength={1}
      hint="3 to 6 digits."
    />
    <p class="preview">
      Example with the saved format: <code>{settings.rcdNumbering.preview}</code>
    </p>
  </fieldset>
  <fieldset>
    <legend>Disbursement voucher (DV)</legend>
    <TextField label="DV number format" bind:value={dvPattern} maxlength={40} hint={tokens} />
    <TextField
      label="DV serial digits"
      bind:value={dvSerialDigits}
      inputmode="numeric"
      maxlength={1}
      hint="3 to 6 digits."
    />
    <p class="preview">
      Example with the saved format: <code>{settings.dvNumbering.preview}</code>
    </p>
  </fieldset>
  <SaveRow
    label="Save number formats"
    busy={saving.busy}
    saved={saving.saved}
    error={saving.error}
  />
</form>

<style>
  fieldset {
    margin: 0 0 1rem;
    padding: 0.75rem 1rem 0.25rem;
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }
  legend {
    padding: 0 0.35rem;
    font-weight: 600;
  }
  .preview {
    color: var(--text-muted);
  }
</style>
