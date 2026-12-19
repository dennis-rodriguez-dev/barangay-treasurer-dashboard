<script lang="ts">
  import Button from '../../components/Button.svelte';

  /** A tab's Save button with its result: a refusal in red, or a short confirmation. */
  interface Props {
    label: string;
    busy: boolean;
    saved: string;
    error: string;
  }

  let { label, busy, saved, error }: Props = $props();
</script>

{#if error}<p class="message error" role="alert">{error}</p>{/if}
<div class="form-actions">
  <Button type="submit" {busy} busyLabel="Saving…">{label}</Button>
  {#if saved && !error}<span class="saved" role="status">{saved}</span>{/if}
</div>

<style>
  .saved {
    color: var(--success);
    font-weight: 600;
  }
</style>
