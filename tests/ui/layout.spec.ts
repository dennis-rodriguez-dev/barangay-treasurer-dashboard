import {
  ADMIN,
  ENCODER,
  TREASURER,
  expect,
  expectFitsWidth,
  expectNoWindowScroll,
  logIn,
  test,
} from './fixtures';

// The viewport is 1366 x 690: a 1366 x 768 screen less the Windows taskbar and title bar.

test('Login and the database status fit 1366 x 768', async ({ page, openApp }) => {
  await openApp({ devProfile: 'check' });
  await expect(page.getByRole('button', { name: 'Log in' })).toBeInViewport();
  await expectFitsWidth(page);
});

test('the shell fits 1366 x 768 with a long barangay name and every banner', async ({
  page,
  openApp,
}) => {
  await openApp({
    barangayName:
      'Barangay San Isidro Labrador Poblacion Norte, Municipality of Synthetic, Province of Sample',
    devProfile: 'check',
    auditBroken: true,
  });
  await logIn(page, ADMIN);
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeInViewport();
  await expect(page.getByRole('button', { name: 'Lock' })).toBeInViewport();
  await expectFitsWidth(page);
});

test('Change password, Lock and Forgot password fit 1366 x 768', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ENCODER);
  await expect(page.getByRole('button', { name: 'Change password' })).toBeInViewport();
  await expectFitsWidth(page);
  await page.getByRole('button', { name: 'Log out' }).click();

  await logIn(page, ADMIN);
  await page.getByRole('button', { name: 'Lock' }).click();
  await expect(page.getByRole('button', { name: 'Unlock' })).toBeInViewport();
  await expectFitsWidth(page);

  await page.getByRole('button', { name: 'Forgot password?' }).click();
  await expect(page.getByRole('button', { name: 'Set new password' })).toBeVisible();
  await expectFitsWidth(page);
});

test('the shell still fits at the smallest window size, 1024 x 600', async ({ page, openApp }) => {
  await page.setViewportSize({ width: 1024, height: 600 });
  await openApp({ barangayName: 'Barangay Synthetic' });
  await logIn(page, ADMIN);
  await expect(page.getByRole('button', { name: 'Lock' })).toBeInViewport();
  await expectFitsWidth(page);
});

// Regression (PR #19, Windows check): with many rows, the hidden screen-reader text in each row
// ("Edit F-101") escaped the page's scroll area and stretched the window far below the content.
const MANY_ROWS = {
  fiscalYears: [2020, 2021, 2022, 2023, 2024, 2025, 2026, 2027],
  fundTemplateLoaded: true,
  accountSeedLoaded: true,
  auditEntries: 200,
  collectionsReady: true,
  receipts: 60,
  depositsReady: true,
  bankCredits: 60,
  budgetItems: 60,
  vouchers: 60,
  suppliers: 60,
};
const PAGES = {
  Administrator: {
    user: ADMIN,
    pages: [
      'Cashbook',
      'Budget',
      'Disbursements',
      'Users',
      'Audit log',
      'Backup',
      'Settings',
      'About',
    ],
  },
  Treasurer: {
    user: TREASURER,
    pages: [
      'Collections',
      'Deposits',
      'Cashbook',
      'Budget',
      'Disbursements',
      'Suppliers',
      'Fiscal years',
      'Funds',
      'Chart of accounts',
      'Audit log',
      'Backup',
      'About',
    ],
  },
};
for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  for (const [role, { user, pages }] of Object.entries(PAGES)) {
    test(`${role} pages full of records do not make the window scroll at ${size.width} x ${size.height}`, async ({
      page,
      openApp,
    }) => {
      await page.setViewportSize(size);
      await openApp(MANY_ROWS);
      await logIn(page, user);
      const menu = page.getByRole('navigation', { name: 'Main menu' });
      for (const name of ['Dashboard', ...pages]) {
        await menu.getByRole('link', { name, exact: true }).click();
        await expect(page.getByRole('heading', { name, level: 1 })).toBeVisible();
        await expectNoWindowScroll(page);
        // The sidebar stays the height of the window.
        const sidebar = await menu.evaluate((nav) =>
          nav.closest('.sidebar')!.getBoundingClientRect(),
        );
        expect(Math.round(sidebar.bottom)).toBe(size.height);
      }
    });
  }
}
