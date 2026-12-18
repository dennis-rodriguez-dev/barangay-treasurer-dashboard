<script module lang="ts">
  export interface Column<R> {
    key: keyof R & string;
    label: string;
    /** `end` for amounts and other numbers, so their digits line up. */
    align?: 'start' | 'end';
  }
</script>

<script lang="ts" generics="Row extends Record<string, string>">
  /**
   * A read-only table of values that Rust has already formatted (amounts as `₱1,234.56`, dates,
   * names). It computes nothing: no totals, no sorting of amounts. The scroll area can be reached
   * with Tab and scrolled with the arrow keys when the table is wider or taller than its space.
   */
  interface Props {
    /** What the table holds; read out to screen readers and shown above the table. */
    caption: string;
    columns: Column<Row>[];
    rows: Row[];
    /** The column whose value identifies each row. */
    rowKey: keyof Row & string;
    /** Shown instead of the rows when there are none. */
    empty?: string;
    /** Limits the height so long tables scroll inside the page, for example `20rem`. */
    maxHeight?: string;
  }

  let { caption, columns, rows, rowKey, empty = 'Nothing to show.', maxHeight }: Props = $props();

  const id = $props.id();
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex (a scrollable region must be reachable with the keyboard so it can be scrolled with the arrow keys) -->
<div
  class="table-area"
  role="region"
  aria-labelledby="{id}-caption"
  tabindex="0"
  style:max-height={maxHeight}
>
  <table>
    <caption id="{id}-caption">{caption}</caption>
    <thead>
      <tr>
        {#each columns as column (column.key)}
          <th scope="col" class:end={column.align === 'end'}>{column.label}</th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each rows as row (row[rowKey])}
        <tr>
          {#each columns as column (column.key)}
            <td class:end={column.align === 'end'}>{row[column.key]}</td>
          {/each}
        </tr>
      {:else}
        <tr>
          <td class="empty" colspan={columns.length}>{empty}</td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .table-area {
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  caption {
    padding: 0.6rem 0.75rem;
    font-weight: 600;
    text-align: left;
  }
  th,
  td {
    padding: 0.45rem 0.75rem;
    border-top: 1px solid var(--border);
    text-align: left;
    white-space: nowrap;
  }
  th {
    position: sticky;
    top: 0;
    background: #eef0f3;
    font-weight: 600;
  }
  .end {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  tbody tr:nth-child(even) {
    background: #f9fafb;
  }
  .empty {
    color: var(--text-muted);
    text-align: center;
  }
</style>
