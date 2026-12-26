<script lang="ts">
  import Button from '../components/Button.svelte';
  import PasswordField from '../components/PasswordField.svelte';
  import TextField from '../components/TextField.svelte';
  import DatabaseStatus from '../DatabaseStatus.svelte';
  import { messageOf, session } from '../session.svelte';

  let username = $state('');
  let password = $state('');
  let error = $state('');
  let busy = $state(false);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    error = '';
    if (!username.trim() || !password) {
      error = 'Enter your username and password.';
      return;
    }
    busy = true;
    const typed = password;
    password = '';
    try {
      await session.login(username.trim(), typed);
    } catch (failure) {
      error = messageOf(failure);
    } finally {
      busy = false;
    }
  }
</script>

<main class="auth-page">
  <section class="auth-card" aria-labelledby="login-title">
    <p class="app-name">Barangay Treasurer Dashboard</p>
    <h1 id="login-title">Log in</h1>
    {#if session.notice}<p class="message info notice" role="status">{session.notice}</p>{/if}
    {#if error}<p class="message error" role="alert">{error}</p>{/if}
    <form onsubmit={submit} novalidate>
      <TextField label="Username" bind:value={username} autocomplete="username" autofocus />
      <PasswordField label="Password" bind:value={password} autocomplete="current-password" />
      <div class="form-actions">
        <Button type="submit" {busy} busyLabel="Logging in…">Log in</Button>
        <Button variant="link" onclick={() => session.showForgotPassword()}>
          Forgot password?
        </Button>
      </div>
    </form>
  </section>
  <DatabaseStatus status={session.database} />
</main>

<style>
  .notice {
    overflow-wrap: anywhere;
  }
</style>
