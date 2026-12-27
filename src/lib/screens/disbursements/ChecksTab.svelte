<script lang="ts">
  /**
   * The check register (M6-07): every check number used, cancelled ones included. The total is
   * what the issued checks took from cash in bank. Rust adds it up.
   */
  import { untrack } from 'svelte';
  import { listChecks, type CheckRegisterInfo } from '../../api/commands';
  import Button from '../../components/Button.svelte';
  import DataTable from '../../components/DataTable.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import { messageOf, session } from '../../session.svelte';

  /** The choice that filters nothing. Record ids start at 1. */
  const ALL = -1;

  let info = $state<CheckRegisterInfo | null>(null);
  let bankAccountId = $state(ALL);
  let monthId = $state(ALL);
  let error = $state('');
  let busy = $state(false);
  /** Counts the requests, so a slow answer never replaces a newer one. */
  let asked = 0;

  const chosen = (id: number) => (id === ALL ? null : id);

  async function load(page: number) {
    const mine = ++asked;
    busy = true;
    error = '';
    try {
      const request = { bankAccountId: chosen(bankAccountId), monthId: chosen(monthId), page };
      const next = await listChecks(request);
      if (mine === asked) info = next;
    } catch (failure) {
      if (!session.handle(failure) && mine === asked) {
        // The old checks must not stay under the new choice.
        info = info && { ...info, checks: [], issued: 0, cancelled: 0, issuedTotal: '' };
        error = messageOf(failure);
      }
    } finally {
      if (mine === asked) busy = false;
    }
  }

  $effect(() => {
    untrack(() => void load(1));
  });
</script>

{#if info}
  <div class="choices">
    <SelectField
      label="Bank account"
      bind:value={bankAccountId}
      options={[{ id: ALL, label: 'All bank accounts' }, ...info.accounts]}
      onchange={() => load(1)}
    />
    <SelectField
      label="Month"
      bind:value={monthId}
      options={[{ id: ALL, label: 'All months' }, ...info.months]}
      onchange={() => load(1)}
    />
  </div>
{/if}
{#if error}
  <p class="message error" role="alert">{error}</p>
{:else if !info}
  <p role="status">Loading the check register…</p>
{:else}
  <p role="status">
    Issued: <strong>{info.issued}</strong>, for <strong>{info.issuedTotal}</strong>. Cancelled:
    <strong>{info.cancelled}</strong>.
  </p>
  <DataTable
    caption="Check register"
    columns={[
      { key: 'date', label: 'Date' },
      { key: 'number', label: 'Check' },
      { key: 'account', label: 'Bank account', wrap: true },
      { key: 'paid', label: 'Payee and voucher', wrap: true },
      { key: 'amount', label: 'Amount', align: 'end' },
      { key: 'status', label: 'Status', wrap: true },
    ]}
    rows={info.checks.map((check) => ({
      ...check,
      id: String(check.id),
      paid: `${check.payee}, ${check.voucher}`,
      status: check.reason ? `${check.status}: ${check.reason}` : check.status,
    }))}
    rowKey="id"
    empty="No checks here."
    maxHeight="24rem"
  />
  {#if info.pages > 1}
    <nav class="pager" aria-label="Check register pages">
      <Button
        variant="secondary"
        disabled={busy || info.page <= 1}
        onclick={() => load(info!.page - 1)}
      >
        Newer
      </Button>
      <span role="status">Page {info.page} of {info.pages}</span>
      <Button
        variant="secondary"
        disabled={busy || info.page >= info.pages}
        onclick={() => load(info!.page + 1)}
      >
        Older
      </Button>
    </nav>
  {/if}
{/if}

<style>
  .choices {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 20rem));
    gap: 0 1rem;
  }
  .pager {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: center;
    margin: 0.75rem 0 0;
  }
</style>
