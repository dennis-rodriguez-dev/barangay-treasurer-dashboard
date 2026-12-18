<script lang="ts">
  import Button from '../components/Button.svelte';
  import { session } from '../session.svelte';
  import ChangePasswordForm from './ChangePasswordForm.svelte';

  let leaving = $state(false);

  async function logout() {
    leaving = true;
    try {
      await session.logout();
    } finally {
      leaving = false;
    }
  }
</script>

<main class="auth-page">
  <section class="auth-card" aria-labelledby="change-title">
    <p class="app-name">Barangay Treasurer Dashboard</p>
    <h1 id="change-title">Change your password</h1>
    <p>
      Welcome, <strong>{session.info?.user.fullName}</strong>. Before you continue, replace the
      password you were given with one only you know.
    </p>
    <ChangePasswordForm onchanged={() => {}} autofocus />
    <div class="form-actions">
      <Button variant="link" busy={leaving} busyLabel="Logging out…" onclick={logout}>
        Log out
      </Button>
    </div>
  </section>
</main>
