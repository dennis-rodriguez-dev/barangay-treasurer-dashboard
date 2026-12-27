<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { BudgetItemInfo } from '../../api/commands';
  import DataTable from '../../components/DataTable.svelte';

  /** The items of a budget, by class, fund and account, as Rust ordered and formatted them. */
  interface Props {
    caption: string;
    items: BudgetItemInfo[];
    empty: string;
    /** Buttons for one item, given its id. */
    actions?: Snippet<[BudgetItemInfo]>;
  }

  let { caption, items, empty, actions }: Props = $props();

  const rows = $derived(
    items.map(({ id, classLabel, account, fund, amount }) => ({
      id: String(id),
      classLabel,
      account,
      fund,
      amount,
    })),
  );
  const itemOf = (id: string) => items.find((item) => String(item.id) === id);
</script>

{#snippet rowActions(row: { id: string })}
  {@const item = itemOf(row.id)}
  {#if item}{@render actions?.(item)}{/if}
{/snippet}

<DataTable
  {caption}
  columns={[
    { key: 'classLabel', label: 'Class', wrap: true },
    { key: 'account', label: 'Expense account', wrap: true },
    { key: 'fund', label: 'Fund' },
    { key: 'amount', label: 'Amount', align: 'end' },
  ]}
  {rows}
  rowKey="id"
  {empty}
  maxHeight="24rem"
  actions={actions ? rowActions : undefined}
/>
