<script lang="ts">
  /**
   * Development builds only (decision 0008): every component of the kit, with synthetic values,
   * so each can be tried with the keyboard. It is behind the debug-only test feature in Rust and
   * loaded only when `import.meta.env.DEV` is true, so release builds contain neither the page
   * nor this file. Nothing here calls a command or saves anything.
   */
  import Button from '../components/Button.svelte';
  import ConfirmPost from '../components/ConfirmPost.svelte';
  import DataTable from '../components/DataTable.svelte';
  import DateField from '../components/DateField.svelte';
  import Dialog from '../components/Dialog.svelte';
  import PasswordField from '../components/PasswordField.svelte';
  import PesoField from '../components/PesoField.svelte';
  import StrengthMeter from '../components/StrengthMeter.svelte';
  import Tabs from '../components/Tabs.svelte';
  import TextField from '../components/TextField.svelte';

  /** A marker the dist/ check looks for, to prove this page never ships. */
  export const DEV_ONLY_MARKER = 'btd-dev-only-component-gallery';

  let text = $state('');
  let password = $state('');
  let amount = $state('');
  let date = $state('');
  let dialogOpen = $state(false);
  let confirmOpen = $state(false);
  let refuseNext = $state(false);
  let confirmError = $state('');
  let lastAction = $state('Nothing posted yet.');
  let sampleTab = $state('first');
  const sampleTabs = [
    { key: 'first', label: 'First tab' },
    { key: 'second', label: 'Second tab' },
    { key: 'third', label: 'Third tab' },
  ];

  // Synthetic, already-formatted display values, as a command would return them.
  const rows = [
    { id: '1', number: 'OR 0000101', payor: 'Juan Dela Cruz (sample)', amount: '₱1,250.00' },
    { id: '2', number: 'OR 0000102', payor: 'Maria Santos (sample)', amount: '₱75.50' },
    { id: '3', number: 'OR 0000103', payor: 'Sample Store', amount: '₱12,000.00' },
  ];
  const columns = [
    { key: 'number' as const, label: 'OR number' },
    { key: 'payor' as const, label: 'Payor' },
    { key: 'amount' as const, label: 'Amount', align: 'end' as const },
  ];

  async function demoPost() {
    confirmError = '';
    if (refuseNext) {
      confirmError = 'Demo refusal: this is how a command error is shown. Nothing was posted.';
      throw new Error('refused');
    }
    lastAction = 'Posted (demo only: nothing was saved).';
  }
</script>

<h1 id="page-title" tabindex="-1">Component gallery</h1>
<p class="message info" data-marker={DEV_ONLY_MARKER}>
  Development builds only. Synthetic values; nothing here is saved.
</p>

<div class="grid">
  <section aria-labelledby="fields-title">
    <h2 id="fields-title">Fields</h2>
    <TextField label="Text field" bind:value={text} hint="A hint under the field." />
    <PasswordField label="Password field" bind:value={password} autocomplete="new-password">
      {#snippet below()}<StrengthMeter {password} />{/snippet}
    </PasswordField>
    <PesoField
      label="Amount"
      bind:value={amount}
      hint="Digits, commas and one decimal point. Rust checks the amount."
    />
    <p class="as-typed">Sent to the command as typed: <code>{amount || '(empty)'}</code></p>
    <DateField label="Date" bind:value={date} min="2026-01-01" max="2026-12-31" />
    <p class="as-typed">Sent to the command: <code>{date || '(empty)'}</code></p>
    <TextField label="Field with an error" value="" error="This is how a refusal is shown." />
  </section>

  <section aria-labelledby="actions-title">
    <h2 id="actions-title">Buttons and dialogs</h2>
    <div class="form-actions">
      <Button onclick={() => (dialogOpen = true)}>Open a dialog</Button>
      <Button variant="secondary" onclick={() => (confirmOpen = true)}>
        Post a sample receipt
      </Button>
      <Button variant="link" onclick={() => (lastAction = 'Link button pressed.')}>
        Link button
      </Button>
      <Button busy busyLabel="Working…">Busy</Button>
    </div>
    <label class="check">
      <input type="checkbox" bind:checked={refuseNext} />
      Make the next post fail (to see a refusal)
    </label>
    <p role="status">{lastAction}</p>

    <h2>Table</h2>
    <DataTable caption="Sample official receipts" {columns} {rows} rowKey="id" />
    <DataTable
      caption="An empty table"
      {columns}
      rows={[]}
      rowKey="id"
      empty="No receipts in this period."
    />

    <h2>Tabs</h2>
    <Tabs label="Sample tabs" tabs={sampleTabs} bind:selected={sampleTab}>
      {#snippet panel(key)}
        <p>
          Showing the {sampleTabs.find((tab) => tab.key === key)?.label.toLowerCase()}. Use the
          arrow keys, Home and End on the tabs.
        </p>
      {/snippet}
    </Tabs>
  </section>
</div>

<Dialog bind:open={dialogOpen} title="A dialog">
  <p>Press Esc or a button to close it. The keyboard stays inside while it is open.</p>
  {#snippet actions()}
    <Button variant="secondary" onclick={() => (dialogOpen = false)} autofocus>Close</Button>
  {/snippet}
</Dialog>

<ConfirmPost
  bind:open={confirmOpen}
  title="Post this official receipt?"
  summary={[
    { label: 'OR number', value: 'OR 0000104' },
    { label: 'Payor', value: 'Sample Payor' },
    { label: 'Amount', value: '₱500.00' },
  ]}
  error={confirmError}
  onpost={demoPost}
/>

<style>
  .grid {
    display: grid;
    grid-template-columns: minmax(0, 24rem) minmax(0, 1fr);
    gap: 2rem;
    align-items: start;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    min-width: 0;
  }
  .as-typed {
    margin-top: -0.6rem;
    color: var(--text-muted);
    font-size: 0.9rem;
  }
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }
</style>
