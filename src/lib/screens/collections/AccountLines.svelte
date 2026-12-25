<script module lang="ts">
  import type { ReceiptLineRequest } from '../../api/commands';
  import type { SelectOption } from '../../components/SelectField.svelte';

  /** What a form offers for its lines, as Rust returned it. */
  export interface LineOptions {
    accounts: SelectOption[];
    funds: SelectOption[];
    defaultFundId: number | null;
    maxLines: number;
  }

  export interface Line extends ReceiptLineRequest {
    /** Identifies the line on screen only. */
    key: number;
  }

  let nextKey = 1;

  /** Typed lines ready to edit, or one empty line. */
  export function startLines(options: LineOptions, typed: ReceiptLineRequest[] = []): Line[] {
    if (typed.length === 0) return [emptyLine(options)];
    return typed.map((line) => ({ key: nextKey++, ...line }));
  }

  /** The lines as a command takes them. */
  export function lineRequests(lines: Line[]): ReceiptLineRequest[] {
    return lines.map(({ accountId, fundId, amount }) => ({ accountId, fundId, amount }));
  }

  function emptyLine(options: LineOptions): Line {
    return { key: nextKey++, accountId: 0, fundId: options.defaultFundId ?? 0, amount: '' };
  }
</script>

<script lang="ts">
  /**
   * The lines of a receipt or a bank credit: an income account, a fund and an amount each. Rust
   * checks the lines and adds them up.
   */
  import Button from '../../components/Button.svelte';
  import PesoField from '../../components/PesoField.svelte';
  import SelectField from '../../components/SelectField.svelte';

  interface Props {
    lines: Line[];
    options: LineOptions;
    accountLabel: string;
  }

  let { lines = $bindable(), options, accountLabel }: Props = $props();
</script>

{#each lines as line, index (line.key)}
  <div class="line" role="group" aria-label={`Line ${index + 1}`}>
    <SelectField
      label={accountLabel}
      bind:value={line.accountId}
      options={options.accounts}
      placeholder="Choose an income account"
    />
    <SelectField label="Fund" bind:value={line.fundId} options={options.funds} />
    <PesoField label="Amount" bind:value={line.amount} />
    {#if lines.length > 1}
      <Button
        variant="link"
        onclick={() => (lines = lines.filter((item) => item.key !== line.key))}
      >
        Remove<span class="visually-hidden"> line {index + 1}</span>
      </Button>
    {/if}
  </div>
{/each}
{#if lines.length < options.maxLines}
  <Button variant="link" onclick={() => lines.push(emptyLine(options))}>Add another line</Button>
{/if}

<style>
  .line {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 1.5fr) minmax(0, 1fr) 4.5rem;
    gap: 0 1rem;
    align-items: center;
  }
</style>
