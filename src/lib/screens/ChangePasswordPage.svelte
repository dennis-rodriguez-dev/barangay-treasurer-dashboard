<script lang="ts">
  import { router } from '../router.svelte';
  import { session } from '../session.svelte';
  import ChangePasswordForm from './ChangePasswordForm.svelte';

  let changed = $state(false);

  function back() {
    router.go(session.info?.menu[0]?.key ?? '');
  }
</script>

<h1 id="page-title" tabindex="-1">Change password</h1>
{#if changed}
  <p class="message info" role="status">Your password was changed.</p>
{/if}
<div class="narrow">
  <ChangePasswordForm onchanged={() => (changed = true)} oncancel={back} />
</div>

<style>
  .narrow {
    max-width: 26rem;
  }
</style>
