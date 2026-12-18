<script lang="ts">
  import type { Snippet } from 'svelte';
  import TextField from './TextField.svelte';

  interface Props {
    label: string;
    value?: string;
    /** `current-password` for logging in, `new-password` for a new one. */
    autocomplete?: 'current-password' | 'new-password';
    hint?: string;
    error?: string;
    autofocus?: boolean;
    below?: Snippet;
  }

  let {
    label,
    value = $bindable(''),
    autocomplete = 'current-password',
    hint,
    error,
    autofocus = false,
    below,
  }: Props = $props();

  let shown = $state(false);
</script>

<TextField
  {label}
  bind:value
  type={shown ? 'text' : 'password'}
  {autocomplete}
  {hint}
  {error}
  {autofocus}
  {below}
  maxlength={256}
>
  {#snippet after()}
    <button
      type="button"
      class="toggle"
      aria-pressed={shown}
      aria-label={shown ? `Hide ${label.toLowerCase()}` : `Show ${label.toLowerCase()}`}
      onclick={() => (shown = !shown)}
    >
      {shown ? 'Hide' : 'Show'}
    </button>
  {/snippet}
</TextField>

<style>
  .toggle {
    min-width: 4rem;
    padding: 0 0.6rem;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    font: inherit;
    cursor: pointer;
  }
</style>
