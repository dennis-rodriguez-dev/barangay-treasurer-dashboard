<script lang="ts">
  /**
   * Settings (Administrator, decision 0010): five tabs. Every value and rule comes from Rust;
   * the tabs send what was typed and show what Rust returns.
   */
  import {
    getSecuritySettings,
    getSettings,
    type SecuritySettingsInfo,
    type SettingsInfo,
  } from '../api/commands';
  import Tabs from '../components/Tabs.svelte';
  import { notifyDataChanged } from '../dashboard/refresh.svelte';
  import { messageOf, session } from '../session.svelte';
  import DisplayTab from './settings/DisplayTab.svelte';
  import NumberingTab from './settings/NumberingTab.svelte';
  import ProfileTab from './settings/ProfileTab.svelte';
  import SecurityTab from './settings/SecurityTab.svelte';
  import SignatoriesTab from './settings/SignatoriesTab.svelte';

  const tabs = [
    { key: 'profile', label: 'Barangay profile' },
    { key: 'signatories', label: 'Signatories' },
    { key: 'security', label: 'Security' },
    { key: 'numbering', label: 'Numbering' },
    { key: 'display', label: 'Display' },
  ];

  let settings = $state<SettingsInfo | null>(null);
  let security = $state<SecuritySettingsInfo | null>(null);
  let error = $state('');
  let selected = $state('profile');

  async function load() {
    try {
      [settings, security] = await Promise.all([getSettings(), getSecuritySettings()]);
    } catch (failure) {
      if (!session.handle(failure)) {
        error = messageOf(failure);
      }
    }
  }

  $effect(() => {
    void load();
  });

  /** After a save: show what Rust returned, and refresh the header name and text size. */
  function saved(next: SettingsInfo) {
    settings = next;
    notifyDataChanged();
    void session.refresh();
  }

  function securitySaved(next: SecuritySettingsInfo) {
    security = next;
    notifyDataChanged();
  }
</script>

<h1 id="page-title" tabindex="-1">Settings</h1>
{#if error}
  <p class="message error" role="alert">{error}</p>
{:else if !settings || !security}
  <p role="status">Loading the settings…</p>
{:else}
  <Tabs label="Settings" {tabs} bind:selected>
    {#snippet panel(key)}
      {#if key === 'profile'}
        <ProfileTab settings={settings!} onsaved={saved} />
      {:else if key === 'signatories'}
        <SignatoriesTab settings={settings!} onsaved={saved} />
      {:else if key === 'security'}
        <SecurityTab security={security!} onsaved={securitySaved} />
      {:else if key === 'numbering'}
        <NumberingTab settings={settings!} onsaved={saved} />
      {:else}
        <DisplayTab settings={settings!} onsaved={saved} />
      {/if}
    {/snippet}
  </Tabs>
{/if}

<style>
  :global(.tab-form) {
    max-width: 34rem;
  }
  :global(.tab-form .hint) {
    color: var(--text-muted);
  }
</style>
