<script lang="ts">
  /** About (every signed-in user, M1-13): the app version and license note, from Rust. */
  import { getAbout, type AboutInfo } from '../api/commands';
  import { messageOf, session } from '../session.svelte';

  let info = $state<AboutInfo | null>(null);
  let loadError = $state('');

  $effect(() => {
    getAbout().then(
      (about) => (info = about),
      (failure: unknown) => {
        if (!session.handle(failure)) loadError = messageOf(failure);
      },
    );
  });
</script>

<h1 id="page-title" tabindex="-1">About</h1>
{#if loadError}
  <p class="message error" role="alert">{loadError}</p>
{:else if !info}
  <p role="status">Loading…</p>
{:else}
  <dl>
    <dt>App</dt>
    <dd>{info.appName}</dd>
    <dt>Version</dt>
    <dd>{info.version}</dd>
    <dt>License</dt>
    <dd>{info.license}</dd>
  </dl>
  <p>{info.offline}</p>
{/if}

<style>
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 0.4rem 1.5rem;
    margin: 0 0 1rem;
  }
  dt {
    font-weight: 600;
  }
  dd {
    margin: 0;
  }
</style>
