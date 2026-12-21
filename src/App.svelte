<script lang="ts">
  import { onMount } from 'svelte';
  import ChangePasswordScreen from './lib/screens/ChangePasswordScreen.svelte';
  import DatabaseErrorScreen from './lib/screens/DatabaseErrorScreen.svelte';
  import ForgotPasswordScreen from './lib/screens/ForgotPasswordScreen.svelte';
  import LockScreen from './lib/screens/LockScreen.svelte';
  import LoginScreen from './lib/screens/LoginScreen.svelte';
  import SetupWizard from './lib/screens/SetupWizard.svelte';
  import AppLayout from './lib/shell/AppLayout.svelte';
  import StatusBanners from './lib/shell/StatusBanners.svelte';
  import { session } from './lib/session.svelte';

  onMount(() => {
    void session.start();
  });

  // The saved text size (Settings, Display tab), decided in Rust and carried in the session.
  $effect(() => {
    document.documentElement.classList.toggle('text-larger', session.info?.textSize === 'larger');
  });
</script>

{#if session.phase !== 'shell' && session.phase !== 'starting'}
  <StatusBanners status={session.database} />
{/if}

{#if session.phase === 'starting'}
  <main class="auth-page"><p role="status">Opening the database…</p></main>
{:else if session.phase === 'databaseError'}
  <DatabaseErrorScreen />
{:else if session.phase === 'setup'}
  <SetupWizard />
{:else if session.phase === 'login'}
  <LoginScreen />
{:else if session.phase === 'forgotPassword'}
  <ForgotPasswordScreen />
{:else if session.phase === 'locked'}
  <LockScreen />
{:else if session.phase === 'changePassword'}
  <ChangePasswordScreen />
{:else if session.phase === 'shell'}
  <AppLayout />
{/if}
