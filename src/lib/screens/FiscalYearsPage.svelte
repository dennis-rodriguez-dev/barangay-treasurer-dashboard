<script lang="ts">
  /**
   * Fiscal years (Treasurer, decision 0010). Each year runs from 1 January to 31 December and
   * gets 12 open monthly periods. Rust decides which years can be added, makes the periods and
   * returns every date shown here; this page computes nothing.
   */
  import { createFiscalYear, listFiscalYears, type FiscalYearsInfo } from '../api/commands';
  import Button from '../components/Button.svelte';
  import DataTable from '../components/DataTable.svelte';
  import Dialog from '../components/Dialog.svelte';
  import TextField from '../components/TextField.svelte';
  import { notifyDataChanged } from '../dashboard/refresh.svelte';
  import { messageOf, session } from '../session.svelte';

  let info = $state<FiscalYearsInfo | null>(null);
  let loadError = $state('');
  let shownYear = $state('');
  let dialogOpen = $state(false);
  let newYear = $state('');
  let busy = $state(false);
  let createError = $state('');
  let created = $state('');

  const columns = [
    { key: 'label' as const, label: 'Period' },
    { key: 'startDate' as const, label: 'Starts' },
    { key: 'endDate' as const, label: 'Ends' },
    { key: 'status' as const, label: 'Status' },
  ];

  const shown = $derived(info?.years.find((year) => String(year.year) === shownYear));
  const rows = $derived(
    (shown?.periods ?? []).map((period) => ({
      month: String(period.month),
      label: period.label,
      startDate: period.startDate,
      endDate: period.endDate,
      status: period.status,
    })),
  );

  async function load() {
    try {
      info = await listFiscalYears();
      shownYear = String(info.years[0]?.year ?? '');
    } catch (failure) {
      if (!session.handle(failure)) {
        loadError = messageOf(failure);
      }
    }
  }

  $effect(() => {
    void load();
  });

  function openDialog() {
    newYear = String(info?.lastYear ?? '');
    createError = '';
    dialogOpen = true;
  }

  async function create(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    if (!/^\d{4}$/.test(newYear.trim())) {
      createError = 'Enter the year as four digits, for example 2027.';
      return;
    }
    busy = true;
    createError = '';
    try {
      const year = Number(newYear.trim());
      info = await createFiscalYear({ year });
      shownYear = String(year);
      created = `Fiscal year ${year} was added with 12 open periods.`;
      dialogOpen = false;
      notifyDataChanged();
    } catch (failure) {
      if (!session.handle(failure)) {
        createError = messageOf(failure);
      }
    } finally {
      busy = false;
    }
  }
</script>

<h1 id="page-title" tabindex="-1">Fiscal years</h1>
{#if loadError}
  <p class="message error" role="alert">{loadError}</p>
{:else if !info}
  <p role="status">Loading the fiscal years…</p>
{:else}
  <p class="intro">
    A fiscal year runs from 1 January to 31 December and has 12 monthly accounting periods.
  </p>
  {#if created}<p class="message info" role="status">{created}</p>{/if}
  <div class="toolbar">
    {#if info.years.length > 0}
      <label class="pick">
        <span>Show the periods of</span>
        <select bind:value={shownYear}>
          {#each info.years as year (year.year)}
            <option value={String(year.year)}>Fiscal year {year.year} ({year.status})</option>
          {/each}
        </select>
      </label>
    {/if}
    <Button onclick={openDialog}>Add fiscal year</Button>
  </div>
  {#if shown}
    <DataTable
      caption="Accounting periods of fiscal year {shown.year}, {shown.startDate} to {shown.endDate}"
      {columns}
      {rows}
      rowKey="month"
    />
  {:else}
    <p class="message info">No fiscal years yet. Add the current year to start.</p>
  {/if}
{/if}

<Dialog bind:open={dialogOpen} title="Add fiscal year" {busy}>
  <form onsubmit={create} novalidate>
    <TextField
      label="Year"
      bind:value={newYear}
      inputmode="numeric"
      maxlength={4}
      autofocus
      hint="From {info?.firstYear} to {info?.lastYear}. It gets 12 open monthly periods."
      error={createError}
    />
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={() => (dialogOpen = false)}>
        Cancel
      </Button>
      <Button type="submit" {busy} busyLabel="Adding…">Add fiscal year</Button>
    </div>
  </form>
</Dialog>

<style>
  .intro {
    color: var(--text-muted);
  }
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem 1.5rem;
    align-items: end;
    margin-bottom: 1rem;
  }
  .pick {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    font-weight: 600;
  }
  .dialog-actions {
    justify-content: flex-end;
  }
  select {
    min-height: 2.25rem;
    padding: 0.3rem 0.5rem;
    border: 1px solid #9ca3af;
    border-radius: var(--radius);
    font: inherit;
    font-weight: 400;
    background: var(--surface);
  }
</style>
