<script lang="ts">
  import type { Snippet } from 'svelte';

  /**
   * A modal dialog, using the window's own `<dialog>`: it keeps the keyboard inside while open,
   * closes with Esc (unless `busy`), and gives the focus back to what had it before. Put
   * `autofocus` on the control that should have the focus first.
   */
  interface Props {
    open?: boolean;
    title: string;
    /** While true, Esc does nothing, so a running command is not interrupted. */
    busy?: boolean;
    onclose?: () => void;
    children: Snippet;
    /** The buttons, shown at the bottom right. */
    actions?: Snippet;
  }

  let {
    open = $bindable(false),
    title,
    busy = false,
    onclose,
    children,
    actions,
  }: Props = $props();

  const id = $props.id();
  let dialog: HTMLDialogElement | undefined = $state();

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) {
      dialog.showModal();
    } else if (!open && dialog.open) {
      dialog.close();
    }
  });

  function cancel(event: Event) {
    // Esc.
    event.preventDefault();
    if (!busy) {
      open = false;
    }
  }

  function closed() {
    // The window reports a closing a moment late. By then the dialog may be open again.
    if (dialog?.open) return;
    open = false;
    onclose?.();
  }
</script>

<dialog bind:this={dialog} aria-labelledby="{id}-title" oncancel={cancel} onclose={closed}>
  <h2 id="{id}-title">{title}</h2>
  <div class="body">{@render children()}</div>
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</dialog>

<style>
  dialog {
    width: min(32rem, calc(100vw - 2rem));
    max-height: calc(100vh - 2rem);
    padding: 1.5rem 1.75rem;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    color: var(--text);
    background: var(--surface);
    overflow: auto;
  }
  dialog::backdrop {
    background: rgba(17, 24, 39, 0.45);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    justify-content: flex-end;
    margin-top: 1.25rem;
  }
</style>
