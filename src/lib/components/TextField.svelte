<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    label: string;
    value?: string;
    type?: 'text' | 'password';
    autocomplete?: AutoFill;
    /** Shown under the field, linked to it for screen readers. */
    hint?: string;
    /** Shown under the field in red, and marks the field invalid. */
    error?: string;
    required?: boolean;
    maxlength?: number;
    /** Puts the cursor here when the field appears. */
    autofocus?: boolean;
    /** Extra controls after the input, inside the same row (for example "Show"). */
    after?: Snippet;
    /** Extra content under the hint (for example the strength meter). */
    below?: Snippet;
    spellcheck?: boolean;
  }

  let {
    label,
    value = $bindable(''),
    type = 'text',
    autocomplete,
    hint,
    error,
    required = false,
    maxlength,
    autofocus = false,
    after,
    below,
    spellcheck = false,
  }: Props = $props();

  const id = $props.id();
  let input: HTMLInputElement | undefined = $state();

  $effect(() => {
    if (autofocus) {
      input?.focus();
    }
  });

  const describedBy = $derived(
    [hint ? `${id}-hint` : '', error ? `${id}-error` : ''].filter(Boolean).join(' ') || undefined,
  );
</script>

<div class="field">
  <label for={id}>{label}</label>
  <div class="row">
    <input
      bind:this={input}
      {id}
      {type}
      {autocomplete}
      {required}
      {maxlength}
      {spellcheck}
      bind:value
      aria-invalid={error ? 'true' : undefined}
      aria-describedby={describedBy}
    />
    {@render after?.()}
  </div>
  {#if hint}<small id="{id}-hint" class="hint">{hint}</small>{/if}
  {@render below?.()}
  {#if error}<small id="{id}-error" class="error">{error}</small>{/if}
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    margin-bottom: 0.9rem;
  }
  label {
    font-weight: 600;
  }
  .row {
    display: flex;
    gap: 0.5rem;
  }
  input {
    flex: 1;
    min-width: 0;
    min-height: 2.25rem;
    padding: 0.35rem 0.6rem;
    border: 1px solid #9ca3af;
    border-radius: var(--radius);
    font: inherit;
    color: var(--text);
    background: var(--surface);
  }
  input[aria-invalid='true'] {
    border-color: var(--danger);
  }
  .hint {
    color: var(--text-muted);
  }
  .error {
    color: var(--danger);
  }
</style>
