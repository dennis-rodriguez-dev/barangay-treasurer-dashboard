<script module lang="ts">
  export interface Column<R> {
    key: keyof R & string;
    label: string;
    /** `end` for amounts and other numbers, so their digits line up. */
    align?: 'start' | 'end';
    /** Lets long text, such as names, wrap onto more lines instead of widening the table. */
    wrap?: boolean;
  }
</script>

<script lang="ts" generics="Row extends Record<string, string>">
  import type { Snippet } from 'svelte';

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
    /** Buttons for one row (for example Edit), shown in a last column. */
    actions?: Snippet<[Row]>;
    /** The heading of the actions column. */
    actionsLabel?: string;
  }

  let {
    caption,
    columns,
    rows,
    rowKey,
    empty = 'Nothing to show.',
    maxHeight,
    actions,
    actionsLabel = 'Actions',
  }: Props = $props();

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
          <th scope="col" class:end={column.align === 'end'} class:wrap={column.wrap}>
            {column.label}
          </th>
        {/each}
        {#if actions}<th scope="col">{actionsLabel}</th>{/if}
      </tr>
    </thead>
    <tbody>
      {#each rows as row (row[rowKey])}
        <tr>
          {#each columns as column (column.key)}
            <td class:end={column.align === 'end'} class:wrap={column.wrap}>{row[column.key]}</td>
          {/each}
          {#if actions}<td><div class="actions">{@render actions(row)}</div></td>{/if}
        </tr>
      {:else}
        <tr>
          <td class="empty" colspan={columns.length + (actions ? 1 : 0)}>{empty}</td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .table-area {
    /* A scroll area must be the containing block of the hidden "visually-hidden" text in
       its rows, or that text escapes it and stretches the whole window (PR #19). */
    position: relative;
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
  .wrap {
    min-width: 5rem;
    white-space: normal;
  }
  .actions {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
  }
  .empty {
    color: var(--text-muted);
    text-align: center;
  }
</style>
