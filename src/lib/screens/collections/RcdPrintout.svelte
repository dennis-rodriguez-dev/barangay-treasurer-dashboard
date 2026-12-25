<script lang="ts">
  /**
   * The RCD on paper (M2-06): A4 portrait, one line per receipt. It is hidden on the screen and
   * is the only thing printed while an RCD is open (`.printout` in app.css). It shows what Rust
   * stored when the RCD was posted, so that part of a reprint is always the same. Only the print
   * date and part B change: B lists the deposits recorded so far (decision 0017) and leaves blank
   * rows to write on. The layout is provisional (docs/dev/open-questions.md, 4 and 8).
   */
  import type { RcdDetailInfo } from '../../api/commands';

  let { detail }: { detail: RcdDetailInfo } = $props();

  const report = $derived(detail.report);
</script>

<article class="printout">
  <header>
    <p>{report.barangayName}</p>
    <p>{report.municipality}, {report.province}</p>
    <h1>Report of Collections and Deposits</h1>
    <p>
      Printed on {detail.printedOn}. Part B lists the deposits recorded by this date. Everything
      else is as posted.
    </p>
    {#if detail.rcd.reason}
      <p class="cancelled">CANCELLED: {detail.rcd.reason}</p>
    {/if}
  </header>

  <section>
    <h2>A. Collections</h2>
    <table>
      <colgroup>
        <col class="date" />
        <col class="number" />
        <col class="payor" />
        <col />
        <col class="payment" />
        <col class="amount" />
      </colgroup>
      <!-- The browser repeats this on every page of receipts, so loose pages can be told apart. -->
      <thead>
        <tr>
          <th colspan="4">Period: {report.period}</th>
          <th colspan="2" class="amount">RCD No. {detail.rcd.number}</th>
        </tr>
        <tr>
          <th>Date</th>
          <th>OR No.</th>
          <th>Payor</th>
          <th>Nature of collection</th>
          <th>Paid by</th>
          <th class="amount">Amount</th>
        </tr>
      </thead>
      <tbody>
        {#each report.receipts as receipt (receipt.id)}
          <tr>
            <td>{receipt.date}</td>
            <td>{receipt.number}</td>
            <td>{receipt.payor}</td>
            <td>{receipt.nature}</td>
            <td>{receipt.payment}</td>
            <td class="amount">{receipt.amount}</td>
          </tr>
        {/each}
        <tr class="total">
          <td colspan="5">Cash</td>
          <td class="amount">{report.cash}</td>
        </tr>
        <tr class="total">
          <td colspan="5">Checks</td>
          <td class="amount">{report.check}</td>
        </tr>
        <tr class="total">
          <td colspan="5"><strong>Total collections</strong></td>
          <td class="amount"><strong>{report.total}</strong></td>
        </tr>
      </tbody>
    </table>
  </section>

  {#if report.funds.length > 0}
    <section class="together">
      <h2>Summary of collections</h2>
      <table>
        <colgroup><col class="code" /><col /><col class="amount" /></colgroup>
        <tbody>
          {#each [{ name: 'By fund', totals: report.funds }, { name: 'By income account', totals: report.accounts }] as group (group.name)}
            <tr>
              <th colspan="2">{group.name}</th>
              <th class="amount">Amount</th>
            </tr>
            {#each group.totals as total (total.code)}
              <tr>
                <td class="code">{total.code}</td>
                <td>{total.name}</td>
                <td class="amount">{total.amount}</td>
              </tr>
            {/each}
          {/each}
        </tbody>
      </table>
    </section>
  {/if}

  <section class="together">
    <h2>B. Deposits</h2>
    <table class="deposits">
      <thead>
        <tr>
          <th>Bank and account</th>
          <th>Reference</th>
          <th class="date">Date</th>
          <th class="amount">Amount</th>
        </tr>
      </thead>
      <tbody>
        {#each detail.deposits as deposit (deposit.id)}
          <tr>
            <td>{deposit.account}</td>
            <td>{deposit.reference}</td>
            <td>{deposit.date}</td>
            <td class="amount">{deposit.amount}</td>
          </tr>
        {/each}
        {#each [1, 2, 3].slice(detail.deposits.length) as row (row)}
          <tr><td></td><td></td><td></td><td></td></tr>
        {/each}
      </tbody>
    </table>
  </section>

  <section class="together">
    <h2>C. Accountability for official receipts</h2>
    <table>
      <colgroup>
        {#each [1, 2, 3, 4] as part (part)}
          <col class="quantity" /><col />
        {/each}
      </colgroup>
      <thead>
        <tr>
          {#each ['Beginning balance', 'Received', 'Issued', 'Ending balance'] as part (part)}
            <th colspan="2">{part}</th>
          {/each}
        </tr>
        <tr>
          {#each [1, 2, 3, 4] as part (part)}
            <th class="quantity">Qty</th>
            <th>Numbers</th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each report.booklets as booklet (booklet.id)}
          <tr>
            {#each [booklet.beginning, booklet.received, booklet.issued, booklet.ending] as part, index (index)}
              <td class="quantity">{part.quantity}</td>
              <td>{part.numbers}</td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  </section>

  <section class="together certification">
    <p>
      I certify that this report is a true and complete statement of my collections for the period
      stated above.
    </p>
    <div class="signature">
      <p class="name">{report.treasurerName}</p>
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
  h2 {
    margin: 10pt 0 3pt;
    break-after: avoid;
    color: #000;
    font-size: 10pt;
  }
  .cancelled {
    margin-top: 4pt;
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
  .together {
    break-inside: avoid;
  }
  .date {
    width: 58pt;
  }
  .number {
    width: 50pt;
  }
  .payor {
    width: 104pt;
  }
  .payment {
    width: 78pt;
  }
  .code {
    width: 60pt;
  }
  .amount {
    width: 76pt;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  .quantity {
    width: 28pt;
    text-align: right;
  }
  .total td {
    /* Keeps the totals with the last receipt. */
    break-before: avoid;
    text-align: right;
  }
  .total {
    break-before: avoid;
  }
  .deposits td {
    height: 16pt;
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
    border-bottom: 0.5pt solid #000;
    font-weight: 700;
  }
</style>
