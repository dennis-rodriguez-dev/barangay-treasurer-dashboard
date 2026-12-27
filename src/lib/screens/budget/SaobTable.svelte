<script lang="ts">
  /**
   * The statement's table (M5-06), the same on the screen and on paper: the current year and what
   * continues from earlier years, each by expense class. Every figure comes from Rust.
   */
  import type { SaobAmountsInfo, SaobInfo, SaobItemInfo } from '../../api/commands';

  let { saob, paper = false }: { saob: SaobInfo; paper?: boolean } = $props();

  const id = $props.id();
  const parts = $derived([
    {
      title: `Current year appropriations, ${saob.year}`,
      total: 'Total, current year',
      empty: `No budget is posted for ${saob.year}.`,
      part: saob.current,
      name: ({ account, fund }: SaobItemInfo) => `${account} (${fund})`,
    },
    ...(saob.continuing.classes.length > 0
      ? [
          {
            title: 'Continuing appropriations from earlier years',
            total: 'Total, continuing',
            empty: '',
            part: saob.continuing,
            name: ({ account, fund, year }: SaobItemInfo) => `${account} (${fund}), ${year}`,
          },
        ]
      : []),
  ]);
</script>

{#snippet amounts(row: SaobAmountsInfo)}
  <td>{row.original}</td>
  <td>{row.supplemental}</td>
  <td>{row.total}</td>
  <td>{row.obligations}</td>
  <td>{row.balance}</td>
{/snippet}

{#snippet table()}
  <table class:paper>
    {#if !paper}<caption id="{id}-caption">Statement as of {saob.asOf}</caption>{/if}
    <colgroup>
      <col />
      <col class="amount" span="5" />
    </colgroup>
    <!-- The browser repeats this on every printed page, so loose pages can be told apart. -->
    <thead>
      {#if paper}
        <tr><th colspan="6">SAOB, fiscal year {saob.year}, as of {saob.asOf}</th></tr>
      {/if}
      <tr>
        <th scope="col">Account and fund</th>
        <th scope="col" class="end">Original</th>
        <th scope="col" class="end">Supplemental</th>
        <th scope="col" class="end">Total</th>
        <th scope="col" class="end">Obligations</th>
        <th scope="col" class="end">Balance</th>
      </tr>
    </thead>
    {#each parts as { title, total, empty, part, name } (title)}
      <tbody>
        <tr class="part"><th colspan="6" scope="rowgroup">{title}</th></tr>
        {#each part.classes as group (group.label)}
          <tr class="class"><th colspan="6" scope="rowgroup">{group.label}</th></tr>
          {#each group.items as item (`${item.year} ${item.account} ${item.fund}`)}
            <tr>
              <th scope="row">{name(item)}</th>
              {@render amounts(item.amounts)}
            </tr>
          {/each}
          <tr class="sum">
            <th scope="row">Subtotal, {group.label}</th>
            {@render amounts(group.subtotal)}
          </tr>
        {:else}
          <tr><td class="empty" colspan="6">{empty}</td></tr>
        {/each}
        <tr class="sum total">
          <th scope="row">{total}</th>
          {@render amounts(part.total)}
        </tr>
      </tbody>
    {/each}
    {#if parts.length > 1}
      <tbody>
        <tr class="sum total">
          <th scope="row">Total, current year and continuing</th>
          {@render amounts(saob.total)}
        </tr>
      </tbody>
    {/if}
  </table>
{/snippet}

{#if paper}
  {@render table()}
{:else}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (a scrollable region must be reachable with the keyboard so it can be scrolled with the arrow keys) -->
  <div class="table-area" role="region" aria-labelledby="{id}-caption" tabindex="0">
    {@render table()}
  </div>
{/if}

<style>
  .table-area {
    position: relative;
    max-height: 28rem;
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
    padding: 0.4rem;
    border-top: 1px solid var(--border);
    text-align: left;
  }
  tbody th {
    font-weight: 400;
  }
  thead th {
    position: sticky;
    top: 0;
    background: #eef0f3;
    font-weight: 600;
  }
  td,
  .end {
    font-variant-numeric: tabular-nums;
    text-align: right;
    white-space: nowrap;
  }
  .part th,
  .sum th,
  .sum td {
    font-weight: 600;
  }
  .part th,
  .total th,
  .total td {
    background: #f3f4f6;
  }
  .class th {
    font-style: italic;
  }
  .empty {
    text-align: center;
  }

  /* Six columns of large amounts must fit the smallest window with Larger text. */
  @media screen and (max-width: 1200px) {
    table {
      font-size: 0.8em;
    }
    th,
    td {
      padding: 0.35rem 0.25rem;
    }
  }

  /* Sizes are in points, so the screen's Larger text setting never changes the paper. */
  .paper {
    table-layout: fixed;
  }
  .paper th,
  .paper td {
    padding: 2pt 3pt;
    border: 0.5pt solid #000;
    background: none;
    overflow-wrap: anywhere;
    vertical-align: top;
    white-space: normal;
  }
  .paper thead th {
    position: static;
  }
  /* Wide enough for ₱100,000,000.00 on one line. */
  .paper .amount {
    width: 74pt;
  }
  .paper tbody th {
    font-size: 8pt;
  }
  .paper td {
    padding: 2.5pt 2pt 2pt;
    font-size: 7.5pt;
  }
  .paper tr {
    break-inside: avoid;
  }
  /* A heading stays with its first item, and a total with the last one. */
  .paper .part,
  .paper .class {
    break-after: avoid;
  }
  .paper .sum {
    break-before: avoid;
  }
</style>
