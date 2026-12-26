<script lang="ts">
  /**
   * The dashboard's widget host (M1-15, decision 0009). It asks Rust (`get_dashboard`) which
   * widgets this user sees and draws each one it knows in a frame. It computes nothing: every
   * value a widget shows will come from Rust. It refreshes when it opens, when the refresh hook
   * fires and when the window comes back into focus; never on a timer.
   */
  import { getDashboard, type DashboardInfo } from '../api/commands';
  import Button from '../components/Button.svelte';
  import { messageOf, session } from '../session.svelte';
  import { dashboardRefresh } from './refresh.svelte';
  import WelcomeCard from './WelcomeCard.svelte';
  import WidgetFrame from './WidgetFrame.svelte';
  import { widgetLoader } from './widgets';

  let info = $state<DashboardInfo | null>(null);
  let error = $state('');
  let busy = $state(false);
  let latest = 0;

  const shown = $derived(
    (info?.widgets ?? []).flatMap((widget) => {
      const load = widgetLoader(widget.key);
      return load ? [{ ...widget, load }] : [];
    }),
  );

  async function load(): Promise<void> {
    const request = ++latest;
    busy = true;
    try {
      const result = await getDashboard();
      if (request === latest) {
        info = result;
        error = '';
      }
    } catch (failure) {
      if (request === latest && !session.handle(failure)) {
        error = messageOf(failure);
      }
    } finally {
      if (request === latest) busy = false;
    }
  }

  // On open, and again each time the refresh hook fires.
  $effect(() => {
    void dashboardRefresh.version;
    void load();
  });

  // When the window comes back into focus.
  $effect(() => {
    const onFocus = () => void load();
    const onVisible = () => {
      if (document.visibilityState === 'visible') void load();
    };
    window.addEventListener('focus', onFocus);
    document.addEventListener('visibilitychange', onVisible);
    return () => {
      window.removeEventListener('focus', onFocus);
      document.removeEventListener('visibilitychange', onVisible);
    };
  });
</script>

<WelcomeCard todayLabel={info?.todayLabel ?? null} lastBackup={info?.lastBackup ?? null} />

{#if error}
  <div class="error" role="alert">
    <p>{error}</p>
    <Button variant="secondary" {busy} busyLabel="Loading…" onclick={() => void load()}>
      Retry
    </Button>
  </div>
{:else if info && shown.length === 0}
  <p class="muted">
    Summaries of collections, funds and budget will appear here as those parts of the app are added.
  </p>
{:else if shown.length > 0}
  <div class="widgets">
    {#each shown as widget (widget.key)}
      <WidgetFrame title={widget.title}>
        {#await widget.load() then module}
          <module.default />
        {/await}
      </WidgetFrame>
    {/each}
  </div>
{/if}

<style>
  .muted {
    color: var(--text-muted);
  }
  .widgets {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(18rem, 1fr));
    gap: 1rem;
  }
  .error {
    padding: 0.75rem 1rem;
    color: var(--danger);
    background: var(--danger-bg);
    border: 1px solid var(--danger);
    border-radius: var(--radius);
  }
  .error p {
    margin: 0 0 0.5rem;
  }
</style>
