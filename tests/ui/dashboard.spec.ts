import {
  ADMIN,
  calls,
  expect,
  expectFitsWidth,
  expireSession,
  failDashboard,
  logIn,
  notifyDataChanged,
  test,
  TREASURER,
} from './fixtures';
import type { Page } from '@playwright/test';

// M1-15: the dashboard shell. The widget list and the date come from Rust; the stand-in returns
// synthetic values. The real rules are tested in crates/storage/tests/command_guard.rs.

async function dashboardCalls(page: Page): Promise<number> {
  return (await calls(page)).filter((call) => call === 'get_dashboard').length;
}

function trackErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  return errors;
}

test('the dashboard renders with no widgets and no errors', async ({ page, openApp }) => {
  const errors = trackErrors(page);
  await openApp();
  await logIn(page, TREASURER);
  await expect(page.getByRole('heading', { name: 'Dashboard', level: 1 })).toBeVisible();
  const welcome = page.getByRole('region', { name: 'Welcome, Tomas Treasurer' });
  await expect(welcome).toBeVisible();
  await expect(welcome).toContainText('Treasurer');
  await expect(welcome).toContainText('Barangay profile not set up');
  await expect(welcome).toContainText('Friday, 18 December 2026');
  await expect(page.getByText('Summaries of collections, funds and budget')).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
  expect(await dashboardCalls(page)).toBe(1);
  expect(errors).toEqual([]);
});

test('the welcome card shows the barangay name once the profile exists', async ({
  page,
  openApp,
}) => {
  await openApp({ barangayName: 'Barangay Sample Poblacion' });
  await logIn(page, ADMIN);
  const welcome = page.getByRole('region', { name: 'Welcome, Ana Administrator' });
  await expect(welcome).toContainText('Administrator');
  await expect(welcome).toContainText('Barangay Sample Poblacion');
  await expect(welcome).not.toContainText('not set up');
});

test('listed widgets are drawn in their frames and unknown ones are skipped', async ({
  page,
  openApp,
}) => {
  const errors = trackErrors(page);
  await openApp({
    widgets: [
      { key: 'development-sample', title: 'Sample widget (development)' },
      { key: 'from-a-newer-version', title: 'Unknown widget' },
    ],
  });
  await logIn(page, ADMIN);
  const sample = page.getByRole('region', { name: 'Sample widget (development)' });
  await expect(sample).toBeVisible();
  await expect(sample).toContainText('It has no data.');
  await expect(page.getByText('Unknown widget')).toHaveCount(0);
  await expect(page.getByText('Summaries of collections, funds and budget')).toHaveCount(0);
  await expectFitsWidth(page);
  expect(errors).toEqual([]);
});

test('a failed load shows the message and Retry loads again', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await expect(page.getByText('Summaries of collections, funds and budget')).toBeVisible();

  await failDashboard(page, 'Something went wrong. Nothing was changed.');
  await notifyDataChanged(page);
  const alert = page.getByRole('alert');
  await expect(alert).toContainText('Something went wrong. Nothing was changed.');

  // Keyboard only: Retry is reachable with Tab after the header buttons.
  await failDashboard(page, null);
  await page.getByRole('button', { name: 'Lock' }).focus();
  await page.keyboard.press('Tab');
  await expect(page.getByRole('button', { name: 'Retry' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toHaveCount(0);
  await expect(page.getByText('Summaries of collections, funds and budget')).toBeVisible();
});

test('an ended session on the dashboard shows the Lock screen', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, TREASURER);
  await expect(page.getByRole('heading', { name: 'Dashboard', level: 1 })).toBeVisible();
  await expireSession(page);
  await notifyDataChanged(page);
  await expect(page.getByRole('heading', { name: 'Screen locked' })).toBeVisible();
});

test('the refresh hook and window focus reload the dashboard; idle time does not', async ({
  page,
  openApp,
}) => {
  await page.clock.install();
  await openApp();
  await logIn(page, ADMIN);
  await expect(page.getByText('Summaries of collections, funds and budget')).toBeVisible();
  expect(await dashboardCalls(page)).toBe(1);

  await page.clock.runFor(5 * 60_000);
  expect(await dashboardCalls(page)).toBe(1);

  await notifyDataChanged(page);
  await expect.poll(() => dashboardCalls(page)).toBe(2);

  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect.poll(() => dashboardCalls(page)).toBe(3);
  expect(await calls(page)).not.toContain('record_activity');
});

test('the dashboard fits 1366 x 768', async ({ page, openApp }) => {
  await openApp({
    barangayName:
      'Barangay San Isidro Labrador Poblacion Norte, Municipality of Synthetic, Province of Sample',
    auditBroken: true,
    devProfile: 'check',
  });
  await logIn(page, ADMIN);
  await expect(page.getByRole('region', { name: 'Welcome, Ana Administrator' })).toBeInViewport();
  await expectFitsWidth(page);
});
