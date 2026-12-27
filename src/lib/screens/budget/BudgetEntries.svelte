<script lang="ts">
  import type { BudgetEntryInfo } from '../../api/commands';
  import Button from '../../components/Button.svelte';
  import DataTable from '../../components/DataTable.svelte';

  /** A year's annual or supplemental budgets, newest first, each with a button to open it. */
  interface Props {
    caption: string;
    entries: BudgetEntryInfo[];
    supplemental?: boolean;
    disabled: boolean;
    onopen: (id: number) => void;
  }

  let { caption, entries, supplemental = false, disabled, onopen }: Props = $props();
</script>

<DataTable
  {caption}
  columns={[
    { key: 'number', label: 'Ordinance', wrap: true },
    { key: 'date', label: 'Date' },
    supplemental
      ? { key: 'source', label: 'Money from', wrap: true }
      : { key: 'items', label: 'Items', align: 'end' },
    { key: 'total', label: supplemental ? 'Change' : 'Total', align: 'end' },
    { key: 'status', label: 'Status' },
    // A supplemental budget shows its reason once it is opened; the row has no room for it.
    ...(supplemental ? [] : [{ key: 'reason' as const, label: 'Reason', wrap: true }]),
  ]}
  rows={entries.map((entry) => ({
    id: String(entry.id),
    number: entry.ordinanceNumber,
    date: entry.ordinanceDate,
    source: entry.fundingLabel,
    items: String(entry.itemCount),
    total: entry.total,
    status: entry.status,
    reason: entry.reason,
  }))}
  rowKey="id"
  empty="No supplemental budgets for this year."
  maxHeight="20rem"
>
  {#snippet actions(row)}
    <Button variant="link" {disabled} onclick={() => onopen(Number(row.id))}>
      Open<span class="visually-hidden"> {row.number}, {row.status}</span>
    </Button>
  {/snippet}
</DataTable>
