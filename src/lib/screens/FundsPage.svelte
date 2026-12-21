<script lang="ts">
  /**
   * Funds (Treasurer, decision 0013). Funds are monitoring categories, not bank accounts. Rust
   * checks every field, formats every percentage and decides whether a code can still change;
   * this page computes nothing. Percentages are never enforced: the calculation base, kind and
   * legal reference of template funds are shown as help text only.
   */
  import {
    createFund,
    listFunds,
    loadFundTemplate,
    setFundActive,
    updateFund,
    type FundInfo,
    type FundsInfo,
  } from '../api/commands';
  import Button from '../components/Button.svelte';
  import DataTable from '../components/DataTable.svelte';
  import Dialog from '../components/Dialog.svelte';
  import TextField from '../components/TextField.svelte';
  import { notifyDataChanged } from '../dashboard/refresh.svelte';
  import { messageOf, session } from '../session.svelte';

  let info = $state<FundsInfo | null>(null);
  let loadError = $state('');
  let notice = $state('');
  let actionError = $state('');
  let busy = $state(false);

  let dialogOpen = $state(false);
  let editing = $state<FundInfo | null>(null);
  let code = $state('');
  let name = $state('');
  let setAside = $state('');
  let formError = $state('');

  const columns = [
    { key: 'code' as const, label: 'Code' },
    { key: 'name' as const, label: 'Name', wrap: true },
    { key: 'setAside' as const, label: 'Set-aside', align: 'end' as const },
    { key: 'base' as const, label: 'Base', wrap: true },
    { key: 'status' as const, label: 'Status' },
  ];

  const rows = $derived(
    (info?.funds ?? []).map((fund) => ({
      id: String(fund.id),
      code: fund.code,
      name: fund.name,
      setAside: fund.setAside,
      base: fund.calculationBase || '—',
      status: fund.status,
    })),
  );

  function fundOf(id: string): FundInfo | undefined {
    return info?.funds.find((fund) => String(fund.id) === id);
  }

  function failed(failure: unknown, show: (message: string) => void) {
    if (!session.handle(failure)) {
      show(messageOf(failure));
    }
  }

  async function load() {
    try {
      info = await listFunds();
    } catch (failure) {
      failed(failure, (message) => (loadError = message));
    }
  }

  $effect(() => {
    void load();
  });

  async function loadTemplate() {
    if (busy) return;
    busy = true;
    actionError = '';
    try {
      const result = await loadFundTemplate();
      info = result.funds;
      notice =
        result.added === 0
          ? 'Every standard fund is already in the list. Nothing was changed.'
          : `${result.added} standard fund(s) were added with provisional percentages. Check each one.`;
      notifyDataChanged();
    } catch (failure) {
      failed(failure, (message) => (actionError = message));
    } finally {
      busy = false;
    }
  }

  function openForm(fund: FundInfo | null) {
    editing = fund;
    code = fund?.code ?? '';
    name = fund?.name ?? '';
    setAside = fund?.setAsideInput ?? '0';
    formError = '';
    dialogOpen = true;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    formError = '';
    try {
      if (editing) {
        info = await updateFund({ id: editing.id, code, name, setAside });
        notice = `Fund ${code.trim().toUpperCase()} was saved.`;
      } else {
        info = await createFund({ code, name, setAside });
        notice = `Fund ${code.trim().toUpperCase()} was added.`;
      }
      dialogOpen = false;
      notifyDataChanged();
    } catch (failure) {
      failed(failure, (message) => (formError = message));
    } finally {
      busy = false;
    }
  }

  async function toggle(fund: FundInfo) {
    if (busy) return;
    busy = true;
    actionError = '';
    try {
      info = await setFundActive({ id: fund.id, active: !fund.active });
      notice = `Fund ${fund.code} was ${fund.active ? 'deactivated' : 'reactivated'}.`;
      notifyDataChanged();
    } catch (failure) {
      failed(failure, (message) => (actionError = message));
    } finally {
      busy = false;
    }
  }
</script>

<h1 id="page-title" tabindex="-1">Funds</h1>
{#if loadError}
  <p class="message error" role="alert">{loadError}</p>
{:else if !info}
  <p role="status">Loading the funds…</p>
{:else}
  <p class="intro">
    Funds are monitoring categories, not bank accounts. Set-aside percentages are provisional and
    can be edited; the app does not enforce them.
  </p>
  {#if notice}<p class="message info" role="status">{notice}</p>{/if}
  {#if actionError}<p class="message error" role="alert">{actionError}</p>{/if}
  <div class="toolbar">
    {#if info.templateMissing > 0}
      <Button onclick={loadTemplate} {busy} busyLabel="Loading…">Load standard funds</Button>
    {/if}
    <Button
      variant={info.templateMissing > 0 ? 'secondary' : 'primary'}
      onclick={() => openForm(null)}
    >
      Add fund
    </Button>
  </div>
  <DataTable
    caption="Funds"
    {columns}
    {rows}
    rowKey="id"
    empty="No funds yet. Load the standard funds to start."
    maxHeight="28rem"
  >
    {#snippet actions(row)}
      {@const fund = fundOf(row.id)}
      {#if fund}
        <Button variant="link" onclick={() => openForm(fund)}>
          Edit<span class="visually-hidden"> {fund.code}</span>
        </Button>
        <Button variant="link" disabled={busy} onclick={() => toggle(fund)}>
          {fund.active ? 'Deactivate' : 'Reactivate'}<span class="visually-hidden">
            {fund.code}
          </span>
        </Button>
      {/if}
    {/snippet}
  </DataTable>
{/if}

<Dialog bind:open={dialogOpen} title={editing ? `Edit fund ${editing.code}` : 'Add fund'} {busy}>
  <form onsubmit={save} novalidate>
    {#if editing?.used}
      <p class="fixed-code">
        <strong>Code: {editing.code}</strong><br />
        <small>This fund is used in other records, so its code cannot change.</small>
      </p>
    {:else}
      <TextField
        label="Code"
        bind:value={code}
        maxlength={12}
        autofocus
        hint="Letters, digits and -, for example DF."
      />
    {/if}
    <TextField label="Name" bind:value={name} maxlength={100} autofocus={editing?.used ?? false} />
    <TextField
      label="Set-aside percentage"
      bind:value={setAside}
      inputmode="decimal"
      maxlength={7}
      hint={editing?.calculationBase
        ? `Base: ${editing.calculationBase}. ${editing.kind}. ${editing.legalReference}. Provisional; not enforced.`
        : 'From 0 to 100, at most two decimals. Provisional; not enforced.'}
    />
    {#if formError}<p class="message error" role="alert">{formError}</p>{/if}
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={() => (dialogOpen = false)}>
        Cancel
      </Button>
      <Button type="submit" {busy} busyLabel="Saving…">{editing ? 'Save fund' : 'Add fund'}</Button>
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
    gap: 0.75rem;
    margin-bottom: 1rem;
  }
  .fixed-code small {
    color: var(--text-muted);
  }
  .dialog-actions {
    justify-content: flex-end;
  }
</style>
