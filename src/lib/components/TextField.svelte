<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    label: string;
    value?: string;
    type?: 'text' | 'password' | 'date';
    /** The on-screen keyboard hint, for example `decimal` for amounts. */
    inputmode?: 'text' | 'decimal' | 'numeric';
    /** Earliest and latest value, for date fields (`YYYY-MM-DD`). */
    min?: string;
    max?: string;
    /** Text shown inside the field before the value, for example `₱`. */
    prefix?: string;
    /** Lets a wrapper refuse typed characters before they appear. */
    onbeforeinput?: (event: InputEvent) => void;
    /** Lets a wrapper clean up the value after any change, such as a paste. */
    oninput?: (event: Event) => void;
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
    inputmode,
    min,
    max,
    prefix,
    onbeforeinput,
    oninput,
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
    {#if prefix}<span class="prefix" aria-hidden="true">{prefix}</span>{/if}
    <input
      bind:this={input}
      {id}
      {type}
      {autocomplete}
      {required}
      {maxlength}
      {spellcheck}
      {inputmode}
      {min}
      {max}
      {onbeforeinput}
      {oninput}
      class:has-prefix={!!prefix}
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
  .prefix {
    display: flex;
    align-items: center;
    padding: 0 0.6rem;
    margin-right: -0.5rem;
    border: 1px solid #9ca3af;
    border-right: none;
    border-radius: var(--radius) 0 0 var(--radius);
    background: #eef0f3;
    color: var(--text-muted);
  }
  input.has-prefix {
    border-top-left-radius: 0;
    border-bottom-left-radius: 0;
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
