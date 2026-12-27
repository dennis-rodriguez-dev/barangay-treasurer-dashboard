<script lang="ts">
  import { tick } from 'svelte';
  import { ACCOUNT_PAGES, router } from '../router.svelte';
  import AboutPage from '../screens/AboutPage.svelte';
  import AuditLogPage from '../screens/AuditLogPage.svelte';
  import BackupPage from '../screens/BackupPage.svelte';
  import BudgetPage from '../screens/BudgetPage.svelte';
  import CashbookPage from '../screens/CashbookPage.svelte';
  import ChartOfAccountsPage from '../screens/ChartOfAccountsPage.svelte';
  import ChangePasswordPage from '../screens/ChangePasswordPage.svelte';
  import CollectionsPage from '../screens/CollectionsPage.svelte';
  import DashboardPage from '../screens/DashboardPage.svelte';
  import DepositsPage from '../screens/DepositsPage.svelte';
  import DisbursementsPage from '../screens/DisbursementsPage.svelte';
  import FiscalYearsPage from '../screens/FiscalYearsPage.svelte';
  import FundsPage from '../screens/FundsPage.svelte';
  import NotAvailablePage from '../screens/NotAvailablePage.svelte';
  import SettingsPage from '../screens/SettingsPage.svelte';
  import SuppliersPage from '../screens/SuppliersPage.svelte';
  import UsersPage from '../screens/UsersPage.svelte';
  import { session } from '../session.svelte';
  import Header from './Header.svelte';
  import Sidebar from './Sidebar.svelte';
  import StatusBanners from './StatusBanners.svelte';

  const menu = $derived(session.info?.menu ?? []);
  const allowed = $derived([...menu.map((entry) => entry.key), ...ACCOUNT_PAGES] as string[]);
  /** The page to show: the address if allowed, the first menu page if none. */
  const page = $derived(router.current === '' ? (menu[0]?.key ?? '') : router.current);
  let firstRender = true;

  // Move the keyboard focus to the page title when the page changes, so keyboard and
  // screen-reader users start at the new content.
  $effect(() => {
    void page;
    if (firstRender) {
      firstRender = false;
      return;
    }
    void tick().then(() => document.getElementById('page-title')?.focus());
  });
</script>

<div class="layout">
  <a
    class="skip-link"
    href="#main-content"
    onclick={(event) => {
      event.preventDefault();
      document.getElementById('main-content')?.focus();
    }}
  >
    Skip to main content
  </a>
  <Sidebar {menu} current={page} />
  <div class="column">
    <Header />
    <StatusBanners status={session.database} readOnly={session.info?.readOnly ?? false} />
    <main id="main-content" class="content" tabindex="-1">
      {#if !allowed.includes(page)}
        <NotAvailablePage />
      {:else if page === 'dashboard'}
        <DashboardPage />
      {:else if page === 'collections'}
        <CollectionsPage />
      {:else if page === 'deposits'}
        <DepositsPage />
      {:else if page === 'cashbook'}
        <CashbookPage />
      {:else if page === 'budget'}
        <BudgetPage />
      {:else if page === 'disbursements'}
        <DisbursementsPage />
      {:else if page === 'suppliers'}
        <SuppliersPage />
      {:else if page === 'settings'}
        <SettingsPage />
      {:else if page === 'fiscal-years'}
        <FiscalYearsPage />
      {:else if page === 'funds'}
        <FundsPage />
      {:else if page === 'chart-of-accounts'}
        <ChartOfAccountsPage />
      {:else if page === 'users'}
        <UsersPage />
      {:else if page === 'audit-log'}
        <AuditLogPage />
      {:else if page === 'backup'}
        <BackupPage />
      {:else if page === 'about'}
        <AboutPage />
      {:else if page === 'change-password'}
        <ChangePasswordPage />
      {:else if page === 'component-gallery' && import.meta.env.DEV}
        <!-- Development builds only: release builds drop this branch and the file. -->
        {#await import('../screens/ComponentGallery.svelte') then gallery}
          <gallery.default />
        {/await}
      {:else}
        <NotAvailablePage />
      {/if}
    </main>
  </div>
</div>

<style>
  .layout {
    display: grid;
    grid-template-columns: 14rem minmax(0, 1fr);
    height: 100%;
  }
  .column {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .content {
    /* Keeps absolutely positioned text inside this scroll area, not the window. */
    position: relative;
    flex: 1;
    min-height: 0;
    padding: 1.5rem 1.75rem;
    overflow: auto;
  }
  .content:focus {
    outline: none;
  }
  .skip-link {
    position: absolute;
    top: -3rem;
    left: 0.5rem;
    z-index: 10;
    padding: 0.5rem 0.75rem;
    background: var(--surface);
    border: 2px solid var(--accent);
    border-radius: var(--radius);
  }
  .skip-link:focus {
    top: 0.5rem;
  }
</style>
