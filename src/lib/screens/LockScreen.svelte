<script lang="ts">
  import Button from '../components/Button.svelte';
  import PasswordField from '../components/PasswordField.svelte';
  import { messageOf, session } from '../session.svelte';

  let password = $state('');
  let error = $state('');
  let busy = $state(false);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    error = '';
    if (!password) {
      error = 'Enter your password.';
      return;
    }
    busy = true;
    const typed = password;
    password = '';
    try {
      await session.unlock(typed);
    } catch (failure) {
      error = messageOf(failure);
    } finally {
      busy = false;
    }
  }
</script>

<main class="auth-page">
  <section class="auth-card" aria-labelledby="lock-title">
    <p class="app-name">Barangay Treasurer Dashboard</p>
    <h1 id="lock-title">Screen locked</h1>
    <p class="message info" role="status">{session.lockReason}</p>
    <p>
      Signed in as <strong>{session.lockedUser?.fullName}</strong>
      ({session.lockedUser?.username}).
    </p>
    {#if error}<p class="message error" role="alert">{error}</p>{/if}
    <form onsubmit={submit} novalidate>
      <PasswordField
        label="Password"
        bind:value={password}
        autocomplete="current-password"
        autofocus
      />
      <div class="form-actions">
        <Button type="submit" {busy} busyLabel="Unlocking…">Unlock</Button>
        <Button variant="link" onclick={() => session.showLogin()}>Sign in as someone else</Button>
        <Button variant="link" onclick={() => session.showForgotPassword()}>
          Forgot password?
        </Button>
      </div>
    </form>
  </section>
</main>
