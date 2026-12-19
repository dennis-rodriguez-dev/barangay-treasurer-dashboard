/**
 * The dashboard's refresh hook (M1-15, decision 0009). A screen that saves or posts something
 * calls `notifyDataChanged()` after the command succeeds; the open dashboard then asks Rust for
 * its widgets again. It carries no data and computes nothing. There is no timer: the dashboard
 * also refreshes when it opens and when the window comes back into focus.
 */
class DashboardRefresh {
  /** Goes up by one on every change; the widget host watches it. */
  version = $state(0);
}

/** The one refresh hook. */
export const dashboardRefresh = new DashboardRefresh();

/** Call after a command that changed data succeeds, so the dashboard shows fresh values. */
export function notifyDataChanged(): void {
  dashboardRefresh.version += 1;
}
