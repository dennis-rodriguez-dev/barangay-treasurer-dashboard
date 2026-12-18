<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    /** `submit` inside a form; `button` otherwise. */
    type?: 'button' | 'submit';
    /** `primary` for the main action, `secondary` for others, `link` for quiet actions. */
    variant?: 'primary' | 'secondary' | 'link';
    disabled?: boolean;
    /** Shows `busyLabel` and blocks clicks while a command runs. */
    busy?: boolean;
    busyLabel?: string;
    onclick?: (event: MouseEvent) => void;
    /** Gives this button the focus when its dialog opens (dialogs only). */
    autofocus?: boolean;
    children: Snippet;
  }

  let {
    type = 'button',
    variant = 'primary',
    disabled = false,
    busy = false,
    busyLabel = 'Please wait…',
    onclick,
    autofocus = false,
    children,
  }: Props = $props();
</script>

<!-- svelte-ignore a11y_autofocus (used only inside dialogs, where the window moves the focus) -->
<button
  {type}
  class="button {variant}"
  disabled={disabled || busy}
  aria-busy={busy}
  {autofocus}
  {onclick}
>
  {#if busy}{busyLabel}{:else}{@render children()}{/if}
</button>

<style>
  .button {
    min-height: 2.25rem;
    padding: 0.4rem 1rem;
    border: 1px solid transparent;
    border-radius: var(--radius);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .button:disabled {
    cursor: not-allowed;
    opacity: 0.6;
  }
  .primary {
    background: var(--accent);
    color: var(--accent-text);
  }
  .primary:not(:disabled):hover {
    background: var(--accent-hover);
  }
  .secondary {
    background: var(--surface);
    border-color: var(--border);
    color: var(--text);
  }
  .secondary:not(:disabled):hover {
    background: #eef0f3;
  }
  .link {
    min-height: auto;
    padding: 0.15rem 0.1rem;
    background: none;
    color: var(--accent);
    font-weight: 400;
    text-decoration: underline;
  }
</style>
