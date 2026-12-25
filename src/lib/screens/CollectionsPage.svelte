<script lang="ts">
  /**
   * Collections (Treasurer, decisions 0015 and 0016): official receipts, their booklets and the
   * RCD. Rust checks every rule, adds up every total and formats every value; the tabs send what was typed and
   * show what Rust returns.
   */
  import Tabs from '../components/Tabs.svelte';
  import BookletsTab from './collections/BookletsTab.svelte';
  import RcdTab from './collections/RcdTab.svelte';
  import ReceiptsTab from './collections/ReceiptsTab.svelte';

  const tabs = [
    { key: 'receipts', label: 'Receipts' },
    { key: 'booklets', label: 'OR booklets' },
    { key: 'rcd', label: 'RCD' },
  ];
</script>

<h1 id="page-title" tabindex="-1">Collections</h1>
<Tabs label="Collections" {tabs}>
  {#snippet panel(key)}
    {#if key === 'receipts'}
      <ReceiptsTab />
    {:else if key === 'booklets'}
      <BookletsTab />
    {:else}
      <RcdTab />
    {/if}
  {/snippet}
</Tabs>
