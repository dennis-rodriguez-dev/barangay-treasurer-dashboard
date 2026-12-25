<script lang="ts">
  /**
   * Collections (Treasurer, decision 0015): official receipts and their booklets. Rust checks
   * every rule, adds up every total and formats every value; the tabs send what was typed and
   * show what Rust returns.
   */
  import Tabs from '../components/Tabs.svelte';
  import BookletsTab from './collections/BookletsTab.svelte';
  import ReceiptsTab from './collections/ReceiptsTab.svelte';

  const tabs = [
    { key: 'receipts', label: 'Receipts' },
    { key: 'booklets', label: 'OR booklets' },
  ];
</script>

<h1 id="page-title" tabindex="-1">Collections</h1>
<Tabs label="Collections" {tabs}>
  {#snippet panel(key)}
    {#if key === 'receipts'}
      <ReceiptsTab />
    {:else}
      <BookletsTab />
    {/if}
  {/snippet}
</Tabs>
