<script lang="ts">
  import DatabaseStatus from '../DatabaseStatus.svelte';
  import { session } from '../session.svelte';
  import RestoreForm from './RestoreForm.svelte';
</script>

<main class="auth-page">
  <section class="auth-card wide" aria-labelledby="db-error-title">
    <p class="app-name">Barangay Treasurer Dashboard</p>
    <h1 id="db-error-title">The app cannot open its database</h1>
    <p>
      Nothing was changed or deleted. Close the app and start it again. If this message comes back,
      ask for help and show them the details below.
    </p>
    {#if session.database?.restoreOffered}
      <h2>Restore a backup</h2>
      <p>
        If starting again does not help, you can restore the records from a backup file. You need
        the file and its backup password.
      </p>
      <RestoreForm way="recovery" />
    {/if}
  </section>
  <DatabaseStatus status={session.database} open />
</main>
