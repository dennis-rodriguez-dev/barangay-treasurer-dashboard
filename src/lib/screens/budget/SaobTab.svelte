<script lang="ts">
  /**
   * The Statement of Appropriations, Obligations and Balances of a fiscal year, up to the end of
   * a month (M5-06, decision 0020). Rust computes every figure from posted budgets. Nothing here
   * can be typed or changed, only printed.
   */
  import { tick, untrack } from 'svelte';
  import { getSaob, type SaobInfo } from '../../api/commands';
  import Button from '../../components/Button.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import { messageOf, session } from '../../session.svelte';
  import SaobPrintout from './SaobPrintout.svelte';
  import SaobTable from './SaobTable.svelte';

  let { yearId }: { yearId: number } = $props();

  /** 0 until Rust says which month to show first. */
  let month = $state(0);
  let months = $state<SaobInfo['months']>([]);
  let saob = $state<SaobInfo | null>(null);
  let error = $state('');
  /** Counts the requests, so a slow answer never replaces a newer one. */
  let asked = 0;

  $effect(() => untrack(() => void load()));

  async function load() {
    const mine = ++asked;
    // The old figures must not stay under the new month.
    saob = null;
    error = '';
    try {
      const next = await getSaob({ fiscalYearId: yearId, month });
      if (mine !== asked) return;
      months = next.months;
      month = next.month;
      saob = next;
    } catch (failure) {
      if (!session.handle(failure) && mine === asked) error = messageOf(failure);
    }
  }

  /** Reads the statement again first, so the figures and the print date are current. */
  async function print() {
    await load();
    await tick();
    if (saob) window.print();
  }
</script>

<h2>Statement of Appropriations, Obligations and Balances</h2>
{#if months.length > 0}
  <div class="month">
    <SelectField
      label="Up to the end of"
      bind:value={month}
      options={months}
      onchange={() => void load()}
    />
  </div>
{/if}
{#if error}
  <p class="message error" role="alert">{error}</p>
{:else if saob}
  <p class="message warning">{saob.obligationsNote}</p>
  <div class="state">
    <p>{[saob.state, saob.layoutNote].filter(Boolean).join(' ')}</p>
    <Button variant="secondary" onclick={print}>Print</Button>
  </div>
  <SaobTable {saob} />
  <SaobPrintout {saob} />
{:else}
  <p role="status">Loading the statement…</p>
{/if}

<style>
  .month {
    max-width: 14rem;
  }
  .state {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem 1rem;
    margin-bottom: 0.75rem;
  }
  .state p {
    margin: 0;
    color: var(--text-muted);
  }
</style>
