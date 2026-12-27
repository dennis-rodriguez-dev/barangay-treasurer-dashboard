<script lang="ts">
  /**
   * The statement on paper (M5-06): A4 portrait. It is hidden on the screen and is the only thing
   * printed while the statement is open (`.printout` in app.css). The layout is provisional
   * (docs/dev/open-questions.md, question 4). The committee chairperson's name is not kept in the
   * app, so it is written by hand (decision 0020, rule 14).
   */
  import type { SaobInfo } from '../../api/commands';
  import SaobTable from './SaobTable.svelte';

  let { saob }: { saob: SaobInfo } = $props();
</script>

<article class="printout">
  <header>
    <p>{saob.barangayName}</p>
    <p>{[saob.municipality, saob.province].filter(Boolean).join(', ')}</p>
    <h1>Statement of Appropriations, Obligations and Balances</h1>
    <p class="strong">Fiscal year {saob.year}, as of {saob.asOf}</p>
    <p>Printed on {saob.printedOn}.</p>
    {#if saob.state}<p>{saob.state}</p>{/if}
    <p class="strong">{saob.obligationsNote}</p>
    <p>{saob.layoutNote}</p>
  </header>

  <SaobTable {saob} paper />

  <section class="signatures">
    <div>
      <p>Certified correct:</p>
      <p class="name"></p>
      <p>Chairperson, Committee on Appropriations</p>
      <p>Date: ____________________</p>
    </div>
    <div>
      <p>Noted by:</p>
      <p class="name">{saob.punongBarangayName}</p>
      <p>Punong Barangay</p>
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
  .strong {
    font-weight: 700;
  }
  .signatures {
    display: flex;
    justify-content: space-between;
    margin-top: 14pt;
    break-inside: avoid;
  }
  .signatures div {
    width: 210pt;
    text-align: center;
  }
  .signatures div > p:first-child {
    text-align: left;
  }
  .name {
    min-height: 12pt;
    margin-top: 22pt;
    border-bottom: 0.5pt solid #000;
    font-weight: 700;
  }
</style>
