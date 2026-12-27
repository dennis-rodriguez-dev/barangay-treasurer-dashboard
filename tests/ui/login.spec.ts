import { field, ADMIN, calls, expect, logIn, test, TREASURER } from './fixtures';

test('a wrong password shows the same message and clears the field', async ({ page, openApp }) => {
  await openApp();
  await expect(page.getByRole('heading', { name: 'Log in' })).toBeVisible();
  await logIn(page, { username: 'treasurer', password: 'not-the-password' });
  await expect(page.getByRole('alert')).toHaveText('The username or password is incorrect.');
  await expect(field(page, 'Password')).toHaveValue('');
  await logIn(page, { username: 'nobody', password: 'not-the-password' });
  await expect(page.getByRole('alert')).toHaveText('The username or password is incorrect.');
});

test('empty fields are caught before any command runs', async ({ page, openApp }) => {
  await openApp();
  await page.getByRole('button', { name: 'Log in' }).click();
  await expect(page.getByRole('alert')).toHaveText('Enter your username and password.');
  expect(await calls(page)).not.toContain('login');
});

test('the lockout message from Rust is shown', async ({ page, openApp }) => {
  await openApp();
  for (let attempt = 0; attempt < 5; attempt += 1) {
    await logIn(page, { username: 'admin', password: 'wrong-password' });
    await expect(page.getByRole('alert')).toBeVisible();
  }
  await logIn(page, ADMIN);
  await expect(page.getByRole('alert')).toHaveText(
    'This account is locked after 5 failed attempts. Try again in 5 minute(s).',
  );
});

test('logging in opens the shell with the header and the menu from Rust', async ({
  page,
  openApp,
}) => {
  await openApp({ barangayName: 'Barangay Synthetic' });
  await logIn(page, TREASURER);
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();
  const header = page.getByRole('banner');
  await expect(header).toContainText('Barangay Synthetic');
  await expect(header).toContainText('Tomas Treasurer');
  await expect(header).toContainText('Treasurer');
  await expect(header.getByRole('button', { name: 'Lock' })).toBeVisible();
  const menu = page.getByRole('navigation', { name: 'Main menu' });
  await expect(menu.getByRole('link')).toHaveText([
    'Dashboard',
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
  ]);
  await expect(menu.getByRole('link', { name: 'Dashboard' })).toHaveAttribute(
    'aria-current',
    'page',
  );
});

test('the header says when the barangay profile is not set up', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await expect(page.getByRole('banner')).toContainText('Barangay profile not set up');
});

test('the sidebar shows exactly the menu entries Rust returned', async ({ page, openApp }) => {
  await openApp({ galleryInMenu: true });
  await logIn(page, ADMIN);
  await expect(page.getByRole('navigation', { name: 'Main menu' }).getByRole('link')).toHaveText([
    'Dashboard',
    'Cashbook',
    'Budget',
    'Disbursements',
    'Users',
    'Audit log',
    'Backup',
    'Settings',
    'About',
    'Component gallery (development)',
  ]);
});

test('a page outside the menu is not shown', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();
  await page.evaluate(() => (window.location.hash = '#/funds'));
  await expect(page.getByRole('heading', { name: "This page isn't available" })).toBeVisible();
  await page.getByRole('button', { name: 'Go to the first page' }).click();
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();
});

test('log out returns to the Login screen', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await page.getByRole('button', { name: 'Log out' }).click();
  await expect(page.getByRole('heading', { name: 'Log in' })).toBeVisible();
  expect(await calls(page)).toContain('logout');
});

test('the database error screen replaces Login when the database did not open', async ({
  page,
  openApp,
}) => {
  await openApp({ databaseHealth: 'error' });
  await expect(
    page.getByRole('heading', { name: 'The app cannot open its database' }),
  ).toBeVisible();
  await expect(page.getByText('The database key could not be read.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Log in' })).toHaveCount(0);
});

test('the audit warning and the read-only banner stay visible', async ({ page, openApp }) => {
  await openApp({ auditBroken: true });
  await expect(page.getByText('Audit log warning.')).toBeVisible();
  await logIn(page, ADMIN);
  await expect(page.getByText('Audit log warning.')).toBeVisible();
  await expect(page.getByText('Read-only.')).toBeVisible();
});

test('the development profile line is shown', async ({ page, openApp }) => {
  await openApp({ devProfile: 'check' });
  await expect(page.getByText('Development profile')).toBeVisible();
});

// Regression (PR #19, Windows check): the next user opened the page the last user left open.
test('every login opens the Dashboard, whatever page the last user left open', async ({
  page,
  openApp,
}) => {
  await openApp({ fundTemplateLoaded: true });
  const menu = page.getByRole('navigation', { name: 'Main menu' });
  const dashboard = page.getByRole('heading', { name: 'Dashboard', level: 1 });

  await logIn(page, ADMIN);
  await expect(dashboard).toBeVisible();
  await menu.getByRole('link', { name: 'Users' }).click();
  await expect(page.getByRole('heading', { name: 'Users', level: 1 })).toBeVisible();
  await page.getByRole('button', { name: 'Log out' }).click();
  await expect(page.getByRole('heading', { name: 'Log in' })).toBeVisible();
  expect(await page.evaluate(() => window.location.hash)).toBe('');

  await logIn(page, TREASURER);
  await expect(dashboard).toBeVisible();
  await expect(menu.getByRole('link', { name: 'Dashboard' })).toHaveAttribute(
    'aria-current',
    'page',
  );
  await menu.getByRole('link', { name: 'Funds' }).click();
  await expect(page.getByRole('heading', { name: 'Funds', level: 1 })).toBeVisible();
  await page.getByRole('button', { name: 'Log out' }).click();

  await logIn(page, ADMIN);
  await expect(dashboard).toBeVisible();
  await expect(page.getByRole('heading', { name: "This page isn't available" })).toHaveCount(0);

  // Unlocking is a login too (decision 0006), so it also starts on the Dashboard.
  await menu.getByRole('link', { name: 'Audit log' }).click();
  await page.getByRole('button', { name: 'Lock' }).click();
  await field(page, 'Password').fill(ADMIN.password);
  await page.keyboard.press('Enter');
  await expect(dashboard).toBeVisible();
});
