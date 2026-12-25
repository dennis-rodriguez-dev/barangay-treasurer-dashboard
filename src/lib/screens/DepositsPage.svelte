<script lang="ts">
  /**
   * Deposits (Treasurer, decision 0017): deposits of collections, money the bank
   * credits directly, the opening balances and the bank accounts. Rust checks every rule, works out every amount and formats every value; the
   * tabs send what was typed or ticked and show what Rust returns.
   */
  import Tabs from '../components/Tabs.svelte';
  import BankAccountsTab from './deposits/BankAccountsTab.svelte';
  import BankCreditsTab from './deposits/BankCreditsTab.svelte';
  import DepositsTab from './deposits/DepositsTab.svelte';
  import OpeningBalancesTab from './deposits/OpeningBalancesTab.svelte';

  const tabs = [
    { key: 'deposits', label: 'Deposits' },
    { key: 'credits', label: 'Bank credits' },
    { key: 'opening', label: 'Opening balances' },
    { key: 'accounts', label: 'Bank accounts' },
  ];
</script>

<h1 id="page-title" tabindex="-1">Deposits</h1>
<Tabs label="Deposits" {tabs}>
  {#snippet panel(key)}
    {#if key === 'deposits'}
      <DepositsTab />
    {:else if key === 'credits'}
      <BankCreditsTab />
    {:else if key === 'opening'}
      <OpeningBalancesTab />
    {:else}
      <BankAccountsTab />
    {/if}
  {/snippet}
</Tabs>
