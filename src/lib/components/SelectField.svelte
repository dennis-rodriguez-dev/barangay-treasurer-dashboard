<script module lang="ts">
  /** One choice: the id to send to a command and the text Rust returned for it. */
  export interface SelectOption {
    id: number;
    label: string;
  }
</script>

<script lang="ts">
  /** A labelled list of choices, identified by their record id. `0` means nothing is chosen. */
  interface Props {
    label: string;
    value?: number;
    options: SelectOption[];
    /** Shown while nothing is chosen, for example "Choose an account". */
    placeholder?: string;
    onchange?: () => void;
  }

  let { label, value = $bindable(0), options, placeholder, onchange }: Props = $props();
</script>

<label class="field">
  <span>{label}</span>
  <select bind:value {onchange}>
    {#if placeholder}<option value={0} disabled>{placeholder}</option>{/if}
    {#each options as option (option.id)}
      <option value={option.id}>{option.label}</option>
    {/each}
  </select>
</label>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    min-width: 0;
    margin-bottom: 0.9rem;
    font-weight: 600;
  }
  select {
    width: 100%;
    min-height: 2.25rem;
    padding: 0.3rem 0.5rem;
    border: 1px solid #9ca3af;
    border-radius: var(--radius);
    font: inherit;
    font-weight: 400;
    background: var(--surface);
  }
</style>
