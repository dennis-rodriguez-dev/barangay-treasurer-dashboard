<script lang="ts">
  /**
   * First-run setup (M1-14, decision 0014), shown only while Rust reports that no Administrator
   * exists. Steps: Welcome, Barangay profile, Administrator account, Recovery code, Treasurer
   * account, Finish. Rust checks every field, saves the profile and the Administrator in one
   * audited write, and makes the recovery code and the Treasurer's temporary password; this
   * screen decides nothing. Typed passwords are cleared as soon as they are sent, and each secret
   * is cleared when its step is left.
   */
  import { onDestroy, tick } from 'svelte';
  import { createUser } from '../api/commands';
  import Button from '../components/Button.svelte';
  import PasswordField from '../components/PasswordField.svelte';
  import StrengthMeter from '../components/StrengthMeter.svelte';
  import TextField from '../components/TextField.svelte';
  import { messageOf, session } from '../session.svelte';
  import RestoreForm from './RestoreForm.svelte';

  type Step = 'welcome' | 'profile' | 'administrator' | 'code' | 'treasurer' | 'finish';
  const STEPS: { key: Step; label: string }[] = [
    { key: 'welcome', label: 'Welcome' },
    { key: 'profile', label: 'Barangay profile' },
    { key: 'administrator', label: 'Administrator account' },
    { key: 'code', label: 'Recovery code' },
    { key: 'treasurer', label: 'Treasurer account' },
    { key: 'finish', label: 'Finish' },
  ];

  let step = $state<Step>('welcome');
  /** Restoring a backup instead of setting up (M4-06), from the first step only. */
  let restoring = $state(false);
  const stepNumber = $derived(STEPS.findIndex((item) => item.key === step) + 1);
  let error = $state('');
  let busy = $state(false);

  // Barangay profile.
  let barangayName = $state('');
  let municipality = $state('');
  let province = $state('');
  let region = $state('');
  let address = $state('');
  let contact = $state('');

  // Administrator account.
  let adminFullName = $state('');
  let adminUsername = $state('');
  let password = $state('');
  let confirm = $state('');
  let confirmError = $state('');

  // Shown once.
  let recoveryCode = $state('');
  let printedAndSealed = $state(false);
  const printedOn = new Date().toLocaleDateString('en-PH', { dateStyle: 'long' });

  // Treasurer account.
  let treasurerFullName = $state('');
  let treasurerUsername = $state('');
  let temporaryPassword = $state('');

  onDestroy(() => {
    password = '';
    confirm = '';
    recoveryCode = '';
    temporaryPassword = '';
  });

  async function go(next: Step) {
    error = '';
    restoring = false;
    step = next;
    await tick();
    // A step with a form starts in its first field; the others start at their title.
    if (!document.activeElement?.closest('form')) {
      document.getElementById('setup-title')?.focus();
    }
  }

  async function restoreInstead() {
    restoring = true;
    await tick();
    document.getElementById('setup-title')?.focus();
  }

  function profileNext(event: SubmitEvent) {
    event.preventDefault();
    void go('administrator');
  }

  async function createAdministrator(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    error = '';
    confirmError = '';
    if (!password) {
      error = 'Choose a password for the Administrator.';
      return;
    }
    if (password !== confirm) {
      confirmError = 'The two passwords are not the same.';
      confirm = '';
      return;
    }
    busy = true;
    const typed = password;
    password = '';
    confirm = '';
    try {
      recoveryCode = await session.completeSetup({
        barangayName,
        municipality,
        province,
        region,
        address,
        contact,
        username: adminUsername,
        fullName: adminFullName,
        password: typed,
      });
      await go('code');
    } catch (failure) {
      error = messageOf(failure);
    } finally {
      busy = false;
    }
  }

  function codeDone() {
    recoveryCode = '';
    printedAndSealed = false;
    void go('treasurer');
  }

  async function createTreasurer(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    error = '';
    try {
      const result = await createUser({
        username: treasurerUsername,
        fullName: treasurerFullName,
        role: 'treasurer',
      });
      temporaryPassword = result.temporaryPassword ?? '';
      treasurerUsername = result.username;
      await go('finish');
    } catch (failure) {
      if (!session.handle(failure)) error = messageOf(failure);
    } finally {
      busy = false;
    }
  }

  function finish() {
    temporaryPassword = '';
    session.finishSetup();
  }
</script>

<main class="auth-page">
  <section class="auth-card wide setup" aria-labelledby="setup-title">
    <p class="app-name no-print">
      Barangay Treasurer Dashboard · Setup, step {stepNumber} of {STEPS.length}
    </p>
    <ol class="steps no-print" aria-label="Setup steps">
      {#each STEPS as item, index (item.key)}
        <li aria-current={item.key === step ? 'step' : undefined}>{index + 1}. {item.label}</li>
      {/each}
    </ol>

    {#if error}<p class="message error no-print" role="alert">{error}</p>{/if}

    {#if restoring}
      <h1 id="setup-title" tabindex="-1">Restore a backup</h1>
      <p>
        Bring the barangay's records to this computer from a backup file. You need the file and its
        backup password. You do not need to do the setup.
      </p>
      <RestoreForm way="recovery" />
      <div class="form-actions">
        <Button variant="link" onclick={() => go('welcome')}>Back to setup</Button>
      </div>
    {:else if step === 'welcome'}
      <h1 id="setup-title" tabindex="-1">Welcome</h1>
      <p>
        This sets up the app on this computer. It takes about five minutes. You will need the
        barangay's details, a password for the <strong>Administrator</strong>, a printer for the
        recovery code, and the <strong>Treasurer's</strong> name.
      </p>
      <p class="message info">
        There is no master password. If the Administrator forgets their password, the printed
        recovery code is the only way back in, so keep it sealed and safe.
      </p>
      <div class="form-actions">
        <Button onclick={() => go('profile')}>Start setup</Button>
        {#if session.database?.restoreOffered}
          <Button variant="secondary" onclick={restoreInstead}>Restore a backup instead</Button>
        {/if}
      </div>
    {:else if step === 'profile'}
      <h1 id="setup-title" tabindex="-1">Barangay profile</h1>
      <form onsubmit={profileNext} novalidate>
        <TextField label="Barangay name" bind:value={barangayName} maxlength={100} autofocus />
        <TextField label="City or municipality" bind:value={municipality} maxlength={100} />
        <TextField label="Province" bind:value={province} maxlength={100} />
        <TextField label="Region" bind:value={region} maxlength={100} />
        <TextField label="Address (optional)" bind:value={address} maxlength={200} />
        <TextField
          label="Contact (optional)"
          bind:value={contact}
          maxlength={100}
          hint="Telephone, mobile or email."
        />
        <div class="form-actions">
          <Button type="submit">Next</Button>
          <Button variant="secondary" onclick={() => go('welcome')}>Back</Button>
        </div>
      </form>
    {:else if step === 'administrator'}
      <h1 id="setup-title" tabindex="-1">Administrator account</h1>
      <p>
        The Administrator manages the app: settings and accounts. Usually this is the barangay
        secretary or the person in charge of the computer, not the Treasurer.
      </p>
      <form onsubmit={createAdministrator} novalidate>
        <TextField label="Full name" bind:value={adminFullName} maxlength={100} autofocus />
        <TextField
          label="Username"
          bind:value={adminUsername}
          maxlength={32}
          autocomplete="username"
          hint="One word, used to log in."
        />
        <PasswordField label="Password" bind:value={password} autocomplete="new-password">
          {#snippet below()}<StrengthMeter {password} />{/snippet}
        </PasswordField>
        <PasswordField
          label="Type the password again"
          bind:value={confirm}
          autocomplete="new-password"
          error={confirmError}
        />
        <div class="form-actions">
          <Button type="submit" {busy} busyLabel="Saving…">Save and continue</Button>
          <Button variant="secondary" disabled={busy} onclick={() => go('profile')}>Back</Button>
        </div>
      </form>
    {:else if step === 'code'}
      <h1 id="setup-title" tabindex="-1" class="no-print">Recovery code</h1>
      <p class="no-print">
        The barangay profile and the Administrator account were saved. Print this
        <strong>recovery code</strong>, seal it in an envelope and give it to the Punong Barangay.
        It is shown only once.
      </p>
      <p class="print-only">
        Barangay Treasurer Dashboard: Administrator recovery code for <strong>
          {adminUsername}
        </strong>, {barangayName}, issued {printedOn}. Keep it sealed. It can be used once to set a
        new password.
      </p>
      <p class="code" aria-label="Recovery code to print">{recoveryCode}</p>
      <div class="no-print">
        <div class="form-actions">
          <Button variant="secondary" onclick={() => window.print()}>Print the code</Button>
        </div>
        <label class="confirm">
          <input type="checkbox" bind:checked={printedAndSealed} />
          I have printed this code and will keep it sealed.
        </label>
        <div class="form-actions">
          <Button disabled={!printedAndSealed} onclick={codeDone}>Continue</Button>
        </div>
      </div>
    {:else if step === 'treasurer'}
      <h1 id="setup-title" tabindex="-1">Treasurer account</h1>
      <p>
        The Treasurer records the barangay's money. The app makes a temporary password for them;
        they choose their own when they first log in.
      </p>
      <form onsubmit={createTreasurer} novalidate>
        <TextField label="Full name" bind:value={treasurerFullName} maxlength={100} autofocus />
        <TextField
          label="Username"
          bind:value={treasurerUsername}
          maxlength={32}
          hint="One word, used to log in."
        />
        <div class="form-actions">
          <Button type="submit" {busy} busyLabel="Saving…">Create the Treasurer account</Button>
        </div>
      </form>
    {:else}
      <h1 id="setup-title" tabindex="-1">Setup is complete</h1>
      <p>
        Give the Treasurer their username, <strong>{treasurerUsername}</strong>, and this temporary
        password in person. It is shown only now.
      </p>
      <p class="code" aria-label="Temporary password">{temporaryPassword}</p>
      <p>
        When the Treasurer logs in, they choose their own password, then set up the fiscal year, the
        funds and the chart of accounts.
      </p>
      <div class="form-actions">
        <Button onclick={finish}>Go to the dashboard</Button>
      </div>
    {/if}
  </section>
</main>

<style>
  .setup h1 {
    margin-top: 0.5rem;
  }
  .steps {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 0.9rem;
    margin: 0 0 1rem;
    padding: 0;
    list-style: none;
    color: var(--text-muted);
    font-size: 0.85rem;
  }
  .steps [aria-current='step'] {
    color: var(--text);
    font-weight: 700;
  }
  .code {
    margin: 1rem 0;
    padding: 0.75rem;
    border: 2px dashed var(--border);
    font-family: var(--mono);
    font-size: 1.5rem;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-align: center;
    overflow-wrap: anywhere;
  }
  .confirm {
    display: flex;
    gap: 0.5rem;
    align-items: flex-start;
    margin-top: 1rem;
  }
  .confirm input {
    width: 1.1rem;
    height: 1.1rem;
    margin-top: 0.2rem;
  }
  .print-only {
    display: none;
  }
  @media print {
    .print-only {
      display: block;
    }
    .setup {
      border: none;
    }
  }
</style>
