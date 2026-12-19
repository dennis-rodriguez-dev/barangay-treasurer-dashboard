<script lang="ts" module>
  export interface Tab {
    key: string;
    label: string;
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';

  /**
   * Tabs that follow the usual keyboard pattern: Tab reaches the selected tab, the Left and
   * Right arrow keys move to the previous or next tab and show it, Home and End go to the first
   * and last. The panel after the tabs shows the selected tab; Tab moves into it.
   */
  interface Props {
    /** What the tabs are for, read out to screen readers. */
    label: string;
    tabs: Tab[];
    /** The selected tab's key. */
    selected?: string;
    /** The selected tab's content. */
    panel: Snippet<[string]>;
  }

  let { label, tabs, selected = $bindable(tabs[0]?.key ?? ''), panel }: Props = $props();

  const id = $props.id();
  const buttons: HTMLButtonElement[] = $state([]);

  function select(index: number) {
    const tab = tabs[index];
    if (!tab) return;
    selected = tab.key;
    buttons[index]?.focus();
  }

  function onkeydown(event: KeyboardEvent, index: number) {
    const last = tabs.length - 1;
    const next: Record<string, number> = {
      ArrowRight: index === last ? 0 : index + 1,
      ArrowLeft: index === 0 ? last : index - 1,
      Home: 0,
      End: last,
    };
    const target = next[event.key];
    if (target === undefined) return;
    event.preventDefault();
    select(target);
  }
</script>

<div class="tabs" role="tablist" aria-label={label}>
  {#each tabs as tab, index (tab.key)}
    <button
      bind:this={buttons[index]}
      type="button"
      role="tab"
      id="{id}-tab-{tab.key}"
      aria-selected={tab.key === selected}
      aria-controls="{id}-panel"
      tabindex={tab.key === selected ? 0 : -1}
      onclick={() => select(index)}
      onkeydown={(event) => onkeydown(event, index)}
    >
      {tab.label}
    </button>
  {/each}
</div>
<div class="panel" role="tabpanel" id="{id}-panel" aria-labelledby="{id}-tab-{selected}">
  {@render panel(selected)}
</div>

<style>
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
    border-bottom: 1px solid var(--border);
    margin-bottom: 1rem;
  }
  button {
    min-height: 2.25rem;
    padding: 0.4rem 0.9rem;
    border: 1px solid transparent;
    border-bottom: none;
    border-radius: var(--radius) var(--radius) 0 0;
    margin-bottom: -1px;
    background: none;
    font: inherit;
    color: var(--text-muted);
    cursor: pointer;
  }
  button:hover {
    color: var(--text);
  }
  button[aria-selected='true'] {
    border-color: var(--border);
    background: var(--surface);
    color: var(--text);
    font-weight: 600;
  }
  .panel {
    min-width: 0;
  }
</style>
