<script lang="ts">
  import type { BudgetTotalsInfo } from '../../api/commands';
  import DataTable from '../../components/DataTable.svelte';

  /** A budget added up by class and by fund. Rust computes every figure. */
  let { totals }: { totals: BudgetTotalsInfo } = $props();
</script>

<div class="totals">
  <DataTable
    caption="Total by class"
    columns={[
      { key: 'label', label: 'Class', wrap: true },
      { key: 'amount', label: 'Amount', align: 'end' },
    ]}
    rows={totals.classes}
    rowKey="label"
  />
  <DataTable
    caption="Total by fund"
    columns={[
      { key: 'label', label: 'Fund', wrap: true },
      { key: 'amount', label: 'Amount', align: 'end' },
    ]}
    rows={totals.funds}
    rowKey="label"
  />
</div>

<style>
  .totals {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 1rem;
    align-items: start;
    margin: 1rem 0;
  }
</style>
