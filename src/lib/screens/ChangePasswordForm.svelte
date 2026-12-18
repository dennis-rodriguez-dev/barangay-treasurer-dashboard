<script lang="ts">
  import Button from '../components/Button.svelte';
  import PasswordField from '../components/PasswordField.svelte';
  import StrengthMeter from '../components/StrengthMeter.svelte';
  import { messageOf, session } from '../session.svelte';

  interface Props {
    /** Called after the password was changed. */
    onchanged: () => void;
    /** Shows a Cancel button when changing is optional. */
    oncancel?: () => void;
    autofocus?: boolean;
  }

  let { onchanged, oncancel, autofocus = false }: Props = $props();

  let current = $state('');
  let next = $state('');
  let confirm = $state('');
  let error = $state('');
  let confirmError = $state('');
  let busy = $state(false);

  function clear() {
    current = '';
    next = '';
    confirm = '';
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    error = '';
    confirmError = '';
    if (!current || !next) {
      error = 'Enter your current password and a new password.';
      return;
    }
    if (next !== confirm) {
      confirmError = 'The two new passwords are not the same.';
      confirm = '';
      return;
    }
    busy = true;
    const typed = { current, next };
    clear();
    try {
      await session.changePassword(typed.current, typed.next);
      onchanged();
    } catch (failure) {
      error = messageOf(failure);
    } finally {
      busy = false;
    }
  }
</script>

{#if error}<p class="message error" role="alert">{error}</p>{/if}
<form onsubmit={submit} novalidate>
  <PasswordField
    label="Current password"
    bind:value={current}
    autocomplete="current-password"
    {autofocus}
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
    <Button type="submit" {busy} busyLabel="Changing…">Change password</Button>
    {#if oncancel}<Button variant="secondary" onclick={oncancel}>Cancel</Button>{/if}
  </div>
</form>
