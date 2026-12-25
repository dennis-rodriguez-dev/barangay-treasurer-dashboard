<script lang="ts">
  /**
   * What an RCD shows (M2-05, decision 0016), for the preview and for a posted one. Every value
   * is computed and formatted by Rust.
   */
  import type { RcdQuantityInfo, RcdReportInfo } from '../../api/commands';
  import DataTable from '../../components/DataTable.svelte';

  let { report }: { report: RcdReportInfo } = $props();

  const heading = $derived(
    [
      report.period,
      report.barangayName && `${report.barangayName}, ${report.municipality}, ${report.province}`,
      report.treasurerName && `Treasurer: ${report.treasurerName}`,
    ]
      .filter(Boolean)
      .join(' · '),
  );

  const quantity = (part: RcdQuantityInfo) =>
    part.quantity ? `${part.quantity} (${part.numbers})` : '—';

  const totalColumns = (name: string) => [
    { key: 'code' as const, label: 'Code' },
    { key: 'name' as const, label: name, wrap: true },
    { key: 'amount' as const, label: 'Amount', align: 'end' as const },
  ];
</script>

<p>{heading}</p>
<dl class="totals">
  <div>
    <dt>Cash</dt>
    <dd>{report.cash}</dd>
  </div>
  <div>
    <dt>Checks</dt>
    <dd>{report.check}</dd>
  </div>
  <div>
    <dt>Total collections</dt>
    <dd>{report.total}</dd>
  </div>
</dl>

<div class="tables">
  <DataTable
    caption="Receipts reported"
    columns={[
      { key: 'date', label: 'Date' },
      { key: 'number', label: 'Number' },
      { key: 'payor', label: 'Payor', wrap: true },
      { key: 'nature', label: 'Collected for', wrap: true },
      { key: 'payment', label: 'Paid by', wrap: true },
      { key: 'amount', label: 'Amount', align: 'end' },
    ]}
    rows={report.receipts.map((receipt) => ({
      id: String(receipt.id),
      date: receipt.date,
      number: receipt.number,
      payor: receipt.payor || '—',
      nature: receipt.nature,
      payment: receipt.payment || '—',
      amount: receipt.amount,
    }))}
    rowKey="id"
    maxHeight="20rem"
  />
  <div class="pair">
    <DataTable
      caption="By fund"
      columns={totalColumns('Fund')}
      rows={report.funds.map((fund) => ({ ...fund }))}
      rowKey="code"
      empty="Nothing collected."
    />
    <DataTable
      caption="By income account"
      columns={totalColumns('Account')}
      rows={report.accounts.map((account) => ({ ...account }))}
      rowKey="code"
      empty="Nothing collected."
      maxHeight="16rem"
    />
  </div>
  <DataTable
    caption="Accountability for official receipts"
    columns={[
      { key: 'beginning', label: 'Beginning balance', wrap: true },
      { key: 'received', label: 'Received', wrap: true },
      { key: 'issued', label: 'Issued', wrap: true },
      { key: 'ending', label: 'Ending balance', wrap: true },
    ]}
    rows={report.booklets.map((booklet) => ({
      id: String(booklet.id),
      beginning: quantity(booklet.beginning),
      received: quantity(booklet.received),
      issued: quantity(booklet.issued),
      ending: quantity(booklet.ending),
    }))}
    rowKey="id"
    maxHeight="14rem"
  />
</div>

<style>
  .totals {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 2.5rem;
    margin: 0 0 1rem;
  }
  dt {
    color: var(--text-muted);
  }
  dd {
    margin: 0;
    font-size: 1.15rem;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .tables {
    display: grid;
    /* A grid item is as wide as its content unless told otherwise. */
    grid-template-columns: minmax(0, 1fr);
    gap: 1rem;
  }
  .pair {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(22rem, 100%), 1fr));
    gap: 1rem;
    align-items: start;
  }
</style>
