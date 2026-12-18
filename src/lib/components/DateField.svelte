<script lang="ts">
  import TextField from './TextField.svelte';

  /**
   * A date, as `YYYY-MM-DD` (the format the commands take). It uses the field built into the
   * window, which can be filled with the keyboard and shows the date in the PC's usual format.
   * Defaults such as "today" come from Rust (`today_ph`), never from the PC's clock.
   */
  interface Props {
    label: string;
    /** `YYYY-MM-DD`, or '' for none. */
    value?: string;
    min?: string;
    max?: string;
    hint?: string;
    error?: string;
    autofocus?: boolean;
  }

  let { label, value = $bindable(''), min, max, hint, error, autofocus = false }: Props = $props();
</script>

<TextField {label} bind:value type="date" {min} {max} {hint} {error} {autofocus} />
