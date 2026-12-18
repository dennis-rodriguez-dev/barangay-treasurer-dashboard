<script lang="ts">
  import { onDestroy } from 'svelte';
  import { isCommandError, resetPasswordWithRecoveryCode } from '../api/commands';
  import Button from '../components/Button.svelte';
  import PasswordField from '../components/PasswordField.svelte';
  import StrengthMeter from '../components/StrengthMeter.svelte';
  import TextField from '../components/TextField.svelte';
  import { messageOf, session } from '../session.svelte';

  let username = $state(session.lockedUser?.username ?? '');
  let code = $state('');
  let next = $state('');
  let confirm = $state('');
  let error = $state('');
  let confirmError = $state('');
  let busy = $state(false);

  /** The new code to print, shown once. Cleared when leaving this screen. */
  let newCode = $state('');
  let printedAndSealed = $state(false);
  const printedOn = new Date().toLocaleDateString('en-PH', { dateStyle: 'long' });

  onDestroy(() => {
    newCode = '';
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    error = '';
    confirmError = '';
    if (!username.trim() || !code.trim() || !next) {
      error = 'Enter the username, the recovery code and a new password.';
      return;
    }
    if (next !== confirm) {
      confirmError = 'The two new passwords are not the same.';
      confirm = '';
      return;
    }
    busy = true;
    const request = { username: username.trim(), recoveryCode: code, newPassword: next };
    code = '';
    next = '';
    confirm = '';
    try {
      const response = await resetPasswordWithRecoveryCode(request);
      newCode = response.newRecoveryCode;
    } catch (failure) {
      if (isCommandError(failure) && failure.kind === 'databaseUnavailable') {
        session.showLogin();
        return;
      }
      error = messageOf(failure);
    } finally {
      busy = false;
    }
  }

  function done() {
    newCode = '';
    session.showLogin();
  }
</script>

<main class="auth-page">
  {#if !newCode}
    <section class="auth-card wide" aria-labelledby="forgot-title">
      <p class="app-name">Barangay Treasurer Dashboard</p>
      <h1 id="forgot-title">Forgot password</h1>
      <p>
        An <strong>Administrator</strong> can set a new password with the printed recovery code that the
        Punong Barangay keeps sealed.
      </p>
      <p class="message info">
        Treasurer, Encoder or Viewer? Ask your Administrator to reset your password.
      </p>
      {#if error}<p class="message error" role="alert">{error}</p>{/if}
      <form onsubmit={submit} novalidate>
        <TextField label="Username" bind:value={username} autocomplete="username" autofocus />
        <TextField
          label="Recovery code"
          bind:value={code}
          autocomplete="off"
          hint="As printed, for example ABCDE-FGHJK-MNPQR-STVWX. Spaces, dashes and capitals don't matter."
          maxlength={64}
        />
        <PasswordField label="New password" bind:value={next} autocomplete="new-password">
          {#snippet below()}<StrengthMeter password={next} />{/snippet}
        </PasswordField>
        <PasswordField
          label="Type the new password again"
          bind:value={confirm}
          autocomplete="new-password"
          error={confirmError}
        />
        <div class="form-actions">
          <Button type="submit" {busy} busyLabel="Setting the new password…">
            Set new password
          </Button>
          <Button variant="link" onclick={() => session.showLogin()}>Back to log in</Button>
        </div>
      </form>
    </section>
  {:else}
    <section class="auth-card wide new-code" aria-labelledby="code-title">
      <p class="app-name">Barangay Treasurer Dashboard</p>
      <h1 id="code-title">Your password was changed</h1>
      <p class="no-print">
        The old recovery code no longer works. Print this <strong>new recovery code</strong>, seal
        it in an envelope and give it to the Punong Barangay. It is shown only once.
      </p>
      <p class="print-only">
        Barangay Treasurer Dashboard: Administrator recovery code for <strong>{username}</strong>,
        issued {printedOn}. Keep it sealed. It can be used once to set a new password.
      </p>
      <p class="code" aria-label="New recovery code">{newCode}</p>
      <div class="no-print">
        <div class="form-actions">
          <Button variant="secondary" onclick={() => window.print()}>Print the code</Button>
        </div>
        <label class="confirm">
          <input type="checkbox" bind:checked={printedAndSealed} />
          I have printed this code and will keep it sealed.
        </label>
        <div class="form-actions">
          <Button disabled={!printedAndSealed} onclick={done}>Continue to log in</Button>
        </div>
      </div>
    </section>
  {/if}
</main>

<style>
  .code {
    margin: 1rem 0;
    padding: 0.75rem;
    border: 2px dashed var(--border);
    font-family: var(--mono);
    font-size: 1.5rem;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-align: center;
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
    .new-code {
      border: none;
    }
  }
</style>
