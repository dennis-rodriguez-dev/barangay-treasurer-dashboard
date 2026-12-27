<script lang="ts">
  /**
   * The suppliers directory (Treasurer, decision 0021): who disbursement vouchers pay. Rust
   * searches and checks every field. A voucher keeps its own copy of the payee, so editing a
   * supplier here never changes one.
   */
  import { untrack } from 'svelte';
  import {
    createSupplier,
    listSuppliers,
    setSupplierActive,
    updateSupplier,
    type SupplierInfo,
    type SuppliersInfo,
  } from '../api/commands';
  import Button from '../components/Button.svelte';
  import DataTable from '../components/DataTable.svelte';
  import Dialog from '../components/Dialog.svelte';
  import TextField from '../components/TextField.svelte';
  import { notifyDataChanged } from '../dashboard/refresh.svelte';
  import { messageOf, session } from '../session.svelte';

  let info = $state<SuppliersInfo | null>(null);
  let loadError = $state('');
  let notice = $state('');
  let actionError = $state('');
  let busy = $state(false);
  let query = $state('');
  let searched = $state('');

  let dialogOpen = $state(false);
  let editing = $state<SupplierInfo | null>(null);
  let name = $state('');
  let address = $state('');
  let tin = $state('');
  let contactNumber = $state('');
  let formError = $state('');

  const columns = [
    { key: 'name' as const, label: 'Name', wrap: true },
    { key: 'address' as const, label: 'Address', wrap: true },
    { key: 'tin' as const, label: 'TIN' },
    { key: 'contactNumber' as const, label: 'Contact number', wrap: true },
    { key: 'status' as const, label: 'Status' },
  ];

  const rows = $derived(
    (info?.suppliers ?? []).map((supplier) => ({
      id: String(supplier.id),
      name: supplier.name,
      address: supplier.address,
      tin: supplier.tin,
      contactNumber: supplier.contactNumber,
      status: supplier.status,
    })),
  );

  function supplierOf(id: string): SupplierInfo | undefined {
    return info?.suppliers.find((supplier) => String(supplier.id) === id);
  }

  function failed(failure: unknown, show: (message: string) => void) {
    if (!session.handle(failure)) {
      show(messageOf(failure));
    }
  }

  async function refresh() {
    info = await listSuppliers({ query: searched });
  }

  // Load once when the page opens; later searches call refresh() themselves.
  $effect(() => {
    untrack(() =>
      refresh().catch((failure) => failed(failure, (message) => (loadError = message))),
    );
  });

  async function search(event: SubmitEvent) {
    event.preventDefault();
    searched = query;
    actionError = '';
    try {
      await refresh();
    } catch (failure) {
      failed(failure, (message) => (actionError = message));
    }
  }

  function openForm(supplier: SupplierInfo | null) {
    editing = supplier;
    name = supplier?.name ?? '';
    address = supplier?.address ?? '';
    tin = supplier?.tin ?? '';
    contactNumber = supplier?.contactNumber ?? '';
    formError = '';
    dialogOpen = true;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    formError = '';
    try {
      const details = { name, address, tin, contactNumber };
      if (editing) {
        await updateSupplier({ id: editing.id, ...details });
      } else {
        await createSupplier(details);
      }
      notice = `${name.trim()} was ${editing ? 'saved' : 'added'}.`;
      dialogOpen = false;
      await refresh();
      notifyDataChanged();
    } catch (failure) {
      failed(failure, (message) => (formError = message));
    } finally {
      busy = false;
    }
  }

  async function toggle(supplier: SupplierInfo) {
    if (busy) return;
    busy = true;
    actionError = '';
    try {
      await setSupplierActive({ id: supplier.id, active: !supplier.active });
      await refresh();
      notice = `${supplier.name} was ${supplier.active ? 'deactivated' : 'reactivated'}.`;
      notifyDataChanged();
    } catch (failure) {
      failed(failure, (message) => (actionError = message));
    } finally {
      busy = false;
    }
  }
</script>

<h1 id="page-title" tabindex="-1">Suppliers</h1>
{#if loadError}
  <p class="message error" role="alert">{loadError}</p>
{:else if !info}
  <p role="status">Loading the suppliers…</p>
{:else}
  {#if notice}<p class="message info" role="status">{notice}</p>{/if}
  {#if actionError}<p class="message error" role="alert">{actionError}</p>{/if}
  <div class="toolbar">
    <form class="search" role="search" onsubmit={search}>
      <TextField label="Search by name or TIN" bind:value={query} maxlength={100} />
      <Button type="submit" variant="secondary">Search</Button>
    </form>
    <Button onclick={() => openForm(null)}>Add supplier</Button>
  </div>
  <DataTable
    caption={searched.trim()
      ? `Suppliers matching “${searched.trim()}”: ${info.suppliers.length} of ${info.total}`
      : `Suppliers: ${info.total}`}
    {columns}
    {rows}
    rowKey="id"
    empty={info.total === 0 ? 'No suppliers yet.' : 'No supplier matches the search.'}
    maxHeight="26rem"
  >
    {#snippet actions(row)}
      {@const supplier = supplierOf(row.id)}
      {#if supplier}
        <Button variant="link" onclick={() => openForm(supplier)}>
          Edit<span class="visually-hidden"> {supplier.name}</span>
        </Button>
        <Button variant="link" disabled={busy} onclick={() => toggle(supplier)}>
          {supplier.active ? 'Deactivate' : 'Reactivate'}<span class="visually-hidden">
            {supplier.name}
          </span>
        </Button>
      {/if}
    {/snippet}
  </DataTable>
{/if}

<Dialog bind:open={dialogOpen} title={editing ? 'Edit supplier' : 'Add supplier'} {busy}>
  <form onsubmit={save} novalidate>
    <TextField label="Name" bind:value={name} maxlength={100} autofocus />
    <TextField label="Address (optional)" bind:value={address} maxlength={200} />
    <TextField label="TIN (optional)" bind:value={tin} maxlength={40} />
    <TextField label="Contact number (optional)" bind:value={contactNumber} maxlength={40} />
    {#if formError}<p class="message error" role="alert">{formError}</p>{/if}
    <div class="form-actions dialog-actions">
      <Button variant="secondary" disabled={busy} onclick={() => (dialogOpen = false)}>
        Cancel
      </Button>
      <Button type="submit" {busy} busyLabel="Saving…">
        {editing ? 'Save supplier' : 'Add supplier'}
      </Button>
    </div>
  </form>
</Dialog>

<style>
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem 1rem;
    align-items: end;
    margin-bottom: 1rem;
  }
  .search {
    display: flex;
    gap: 0.5rem;
    align-items: end;
  }
  .search :global(.field) {
    margin-bottom: 0;
  }
  .dialog-actions {
    justify-content: flex-end;
  }
</style>
