<script lang="ts">
  /**
   * One cashbook for one month on paper (M3-08): A4 portrait. It is hidden on the screen and is
   * the only thing printed while a book is open (`.printout` in app.css). A closed month prints
   * the names and balances kept when it was closed, so only the print date differs in a reprint.
   * The layout is provisional (docs/dev/open-questions.md).
   */
  import type { CashbookInfo } from '../../api/commands';

  let { book, title }: { book: CashbookInfo; title: string } = $props();
</script>

<article class="printout">
  <header>
    <p>{book.barangayName}</p>
    <p>{[book.municipality, book.province].filter(Boolean).join(', ')}</p>
    <h1>Cashbook: {title}</h1>
    {#if book.bank}
      <p>{book.bank}. Account name: {book.accountName}. Account number: {book.accountNumber}</p>
    {/if}
    <p class="state">
      {book.closedOn ? `Month closed on ${book.closedOn}.` : 'Month open, figures may change.'}
    </p>
    <p>Printed on {book.printedOn}.</p>
    {#if book.unreported}<p>{book.unreported}</p>{/if}
  </header>

  <table>
    <colgroup>
      <col class="date" />
      <col />
      <col class="reference" />
      <col class="amount" />
      <col class="amount" />
      <col class="amount" />
    </colgroup>
    <!-- The browser repeats this on every page, so loose pages can be told apart. -->
    <thead>
      <tr>
        <th colspan="4">{title}{book.accountNumber ? ` ${book.accountNumber}` : ''}</th>
        <th colspan="2" class="amount">{book.month}</th>
      </tr>
      <tr>
        <th>Date</th>
        <th>Particulars</th>
        <th>Reference</th>
        <th class="amount">In</th>
        <th class="amount">Out</th>
        <th class="amount">Balance</th>
      </tr>
    </thead>
    <tbody>
      <tr>
        <td colspan="5"><strong>Opening balance</strong></td>
        <td class="amount"><strong>{book.opening}</strong></td>
      </tr>
      {#each book.lines as line, index (index)}
        <tr>
          <td>{line.date}</td>
          <td>{line.particulars}</td>
          <td>{line.reference}</td>
          <td class="amount">{line.received}</td>
          <td class="amount">{line.paid}</td>
          <td class="amount">{line.balance}</td>
        </tr>
      {:else}
        <tr><td colspan="6">Nothing was posted in this month.</td></tr>
      {/each}
      <tr class="total">
        <td colspan="3"><strong>Totals and closing balance</strong></td>
        <td class="amount"><strong>{book.totalIn}</strong></td>
        <td class="amount"><strong>{book.totalOut}</strong></td>
        <td class="amount"><strong>{book.closing}</strong></td>
      </tr>
    </tbody>
  </table>

  <section class="certification">
    <p>
      I certify that this is a true and complete record of the transactions posted in this cashbook
      for the month stated above.
    </p>
    <div class="signature">
      <p class="name">{book.treasurerName}</p>
      <p>Barangay Treasurer</p>
      <p>Date: ____________________</p>
    </div>
  </section>
</article>

<style>
  /* Sizes are in points, so the screen's Larger text setting never changes the paper. */
  .printout {
    display: none;
    color: #000;
    font-size: 9pt;
    line-height: 1.3;
  }
  @media print {
    .printout {
      display: block;
    }
  }
  p {
    margin: 0;
  }
  header {
    margin-bottom: 8pt;
    text-align: center;
  }
  h1 {
    margin: 6pt 0 0;
    color: #000;
    font-size: 13pt;
  }
  .state {
    font-weight: 700;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
  }
  th,
  td {
    padding: 2pt 3pt;
    border: 0.5pt solid #000;
    overflow-wrap: anywhere;
    text-align: left;
    vertical-align: top;
  }
  tr,
  .certification {
    break-inside: avoid;
  }
  .date {
    width: 62pt;
  }
  .reference {
    width: 86pt;
  }
  .amount {
    width: 78pt;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  /* Keeps the totals with the last entry. */
  .total {
    break-before: avoid;
  }
  .certification {
    margin-top: 14pt;
  }
  .signature {
    width: 200pt;
    margin: 26pt 0 0 auto;
    text-align: center;
  }
  .name {
    min-height: 12pt;
    border-bottom: 0.5pt solid #000;
    font-weight: 700;
  }
</style>
