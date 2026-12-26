<script module lang="ts">
  /** One line of the summary: a label and a value from Rust or exactly as typed. */
  export interface SummaryLine {
    label: string;
    value: string;
  }
</script>

<script lang="ts">
  import Button from './Button.svelte';
  import Dialog from './Dialog.svelte';

  /**
   * The confirm-post pattern: before a record is posted, show what will be posted and say that
   * posting is final. "Go back" has the focus, so pressing Enter by habit posts nothing. The
   * summary lines are values from Rust or exactly as typed; this computes nothing.
   */
  interface Props {
    open?: boolean;
    /** For example "Post this official receipt?". */
    title: string;
    summary: SummaryLine[];
    /** Runs the posting command. Reject with the command's error to keep the dialog open. */
    onpost: () => Promise<void>;
    /** What the user is told before confirming. By default, that posting is final. */
    note?: string;
    /** The confirming button, and what it says while it runs. */
    action?: string;
    busyLabel?: string;
    /** A refusal to show, for example the command's message. */
    error?: string;
  }

  let {
    open = $bindable(false),
    title,
    summary,
    onpost,
    note = "Once posted, this record can't be edited or deleted. A mistake is corrected by cancelling or reversing it, and both are recorded in the audit log.",
    action = 'Post',
    busyLabel = 'Posting…',
    error = '',
  }: Props = $props();

  let busy = $state(false);

  async function post() {
    busy = true;
    try {
      await onpost();
      open = false;
    } catch {
      // The caller shows the refusal in `error`; the dialog stays open.
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open {title} {busy}>
  <dl class="summary">
    {#each summary as line (line.label)}
      <dt>{line.label}</dt>
      <dd>{line.value}</dd>
    {/each}
  </dl>
  <p class="message warning note">{note}</p>
  {#if error}<p class="message error" role="alert">{error}</p>{/if}
  {#snippet actions()}
    <Button variant="secondary" disabled={busy} onclick={() => (open = false)} autofocus>
      Go back
    </Button>
    <Button {busy} {busyLabel} onclick={post}>{action}</Button>
  {/snippet}
</Dialog>

<style>
  .summary {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 0.35rem 1rem;
    margin: 0 0 1rem;
  }
  dt {
    color: var(--text-muted);
  }
  dd {
    margin: 0;
    font-weight: 600;
  }
  dd,
  .note {
    overflow-wrap: anywhere;
  }
</style>
