<script lang="ts">
  /**
   * Disbursements (decision 0021): the vouchers, each posted with its check, and the register of
   * every check number used. The Treasurer posts, cancels and replaces; the Administrator reads.
   * Rust checks every rule, works out every amount and formats every value.
   */
  import Tabs from '../components/Tabs.svelte';
  import ChecksTab from './disbursements/ChecksTab.svelte';
  import VouchersTab from './disbursements/VouchersTab.svelte';

  const tabs = [
    { key: 'vouchers', label: 'Vouchers' },
    { key: 'checks', label: 'Check register' },
  ];
</script>

<h1 id="page-title" tabindex="-1">Disbursements</h1>
<Tabs label="Disbursements" {tabs}>
  {#snippet panel(key)}
    {#if key === 'vouchers'}
      <VouchersTab />
    {:else}
      <ChecksTab />
    {/if}
  {/snippet}
</Tabs>
