<script lang="ts">
  import type { Snippet } from 'svelte';

  /** The titled frame a dashboard widget sits in. Dashboard only; not part of the component kit. */
  interface Props {
    title: string;
    children: Snippet;
  }

  let { title, children }: Props = $props();
  const id = $props.id();
</script>

<section class="frame" aria-labelledby={id}>
  <h2 {id}>{title}</h2>
  {@render children()}
</section>

<style>
  .frame {
    padding: 1rem 1.25rem;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    min-width: 0;
  }
  h2 {
    font-size: 1rem;
    margin-bottom: 0.5rem;
  }
  .frame :global(p:last-child) {
    margin-bottom: 0;
  }
</style>
