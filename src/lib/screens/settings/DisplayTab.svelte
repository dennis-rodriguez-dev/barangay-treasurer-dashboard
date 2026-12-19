<script lang="ts">
  import { untrack } from 'svelte';
  import { saveDisplay, type SettingsInfo } from '../../api/commands';
  import SaveRow from './SaveRow.svelte';
  import { Saving } from './saving.svelte';

  interface Props {
    settings: SettingsInfo;
    onsaved: (settings: SettingsInfo) => void;
  }

  // The form starts from the saved values and keeps what is typed.
  let { settings, onsaved }: Props = $props();

  let textSize = $state(untrack(() => settings.textSize));
  const saving = new Saving();
  const options = [
    { value: 'normal', label: 'Normal' },
    { value: 'larger', label: 'Larger' },
  ];

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void saving.run(async () => {
      onsaved(await saveDisplay({ textSize }));
    }, 'Text size saved.');
  }
</script>

<form class="tab-form" onsubmit={submit} novalidate>
  <fieldset>
    <legend>Text size</legend>
    {#each options as option (option.value)}
      <label class="choice">
        <input type="radio" name="text-size" value={option.value} bind:group={textSize} />
        {option.label}
      </label>
    {/each}
  </fieldset>
  <p class="hint">The text size applies to every screen, for every user of this computer.</p>
  <SaveRow label="Save text size" busy={saving.busy} saved={saving.saved} error={saving.error} />
</form>

<style>
  fieldset {
    margin: 0 0 0.75rem;
    padding: 0;
    border: none;
  }
  legend {
    margin-bottom: 0.4rem;
    font-weight: 600;
  }
  .choice {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2rem;
  }
</style>
