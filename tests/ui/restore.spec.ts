import type { Page } from '@playwright/test';
import {
  ADMIN,
  BACKUP_PASSWORD,
  calls,
  expect,
  expectFitsWidth,
  expectNoWindowScroll,
  failNext,
  field,
  focused,
  logIn,
  test,
  TREASURER,
} from './fixtures';

// M4-05 and M4-06: restoring from the Backup page, the setup wizard and the database error
// screen. The stand-in plays the file window; the real rules are tested in
// crates/storage/tests/restore.rs.

const FILE = 'BarangayTreasurer-backup-2026-12-17-090000.btdbak';
const PASSWORD_LABEL = 'Password of the backup file';

async function openBackup(page: Page) {
  await page
    .getByRole('navigation', { name: 'Main menu' })
    .getByRole('link', { name: 'Backup', exact: true })
    .click();
  await expect(page.getByText('Last backup:')).toBeVisible();
}

async function checkBackup(page: Page, password = BACKUP_PASSWORD) {
  await page.getByRole('button', { name: 'Choose backup file…' }).click();
  await expect(page.getByText(`E:\\Backups\\${FILE}`)).toBeVisible();
  await field(page, PASSWORD_LABEL).fill(password);
  await field(page, PASSWORD_LABEL).press('Enter');
}

const dialog = (page: Page) => page.getByRole('dialog', { name: 'Restore this backup?' });

test('an Administrator checks, confirms by keyboard and logs in again', async ({
  page,
  openApp,
}) => {
  await openApp();
  await logIn(page, ADMIN);
  await openBackup(page);
  await checkBackup(page);

  await expect(dialog(page)).toContainText('Barangay Synthetic, Sample City');
  await expect(dialog(page)).toContainText('Thursday, 17 December 2026, 9:00 AM');
  await expect(dialog(page)).toContainText('will be replaced');
  await expect(dialog(page)).toContainText('safety-copies');
  await expect(dialog(page)).toContainText('everyone must log in again');
  // Enter by habit restores nothing.
  expect(await focused(page)).toBe('button:Go back');
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toBeHidden();
  expect(await calls(page)).not.toContain('restore_backup');
  await expect(field(page, PASSWORD_LABEL)).toHaveValue('');

  await checkBackup(page);
  await page.keyboard.press('Tab');
  expect(await focused(page)).toBe('button:Restore this backup');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Log in', level: 1 })).toBeVisible();
  await expect(page.getByRole('status')).toContainText('The backup was restored.');
  await expect(page.getByRole('status')).toContainText('treasurer-v0007-20261218T083000Z.db');
  await logIn(page, ADMIN);
  await expect(page.getByRole('region', { name: 'Welcome, Ana Administrator' })).toBeVisible();
});

test('the Treasurer is not offered a restore', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, TREASURER);
  await openBackup(page);
  await expect(page.getByRole('heading', { name: 'Restore a backup' })).toHaveCount(0);
});

test('nothing chosen, a wrong password and a failed restore', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await openBackup(page);
  await page.getByRole('button', { name: 'Check the backup' }).click();
  await expect(page.getByRole('alert')).toHaveText('Choose the backup file first.');
  expect(await calls(page)).not.toContain('check_restore_file');

  await checkBackup(page, 'something-else-42');
  await expect(page.getByRole('alert')).toContainText('password is wrong');
  await expect(dialog(page)).toBeHidden();
  await expect(field(page, PASSWORD_LABEL)).toHaveValue('');

  await checkBackup(page);
  await failNext(page, 'restore_backup', 'Nothing was restored: the records are in use.');
  await page.getByRole('button', { name: 'Restore this backup' }).click();
  await expect(dialog(page)).toBeHidden();
  await expect(page.getByRole('alert')).toContainText('the records are in use');
  await expect(page.getByRole('heading', { name: 'Backup', level: 1 })).toBeVisible();
});

test('a new computer restores from the setup wizard', async ({ page, openApp }) => {
  await openApp({ setupNeeded: true });
  await page.getByRole('button', { name: 'Restore a backup instead' }).click();
  await expect(page.getByRole('heading', { name: 'Restore a backup', level: 1 })).toBeFocused();
  // It can be left again.
  await page.getByRole('button', { name: 'Back to setup' }).click();
  await expect(page.getByRole('heading', { name: 'Welcome', level: 1 })).toBeFocused();

  await page.getByRole('button', { name: 'Restore a backup instead' }).click();
  await checkBackup(page);
  await page.getByRole('button', { name: 'Restore this backup' }).click();
  await expect(page.getByRole('heading', { name: 'Log in', level: 1 })).toBeVisible();
  await logIn(page, ADMIN);
  await expect(page.getByRole('region', { name: 'Welcome, Ana Administrator' })).toBeVisible();
  expect(await calls(page)).not.toContain('restore_backup');
});

test('the database error screen offers a restore only when Rust allows it', async ({
  page,
  openApp,
}) => {
  await openApp({ databaseHealth: 'error', restoreOffered: true });
  await expect(
    page.getByRole('heading', { name: 'The app cannot open its database' }),
  ).toBeVisible();
  await checkBackup(page);
  await page.getByRole('button', { name: 'Restore this backup' }).click();
  await expect(page.getByRole('heading', { name: 'Log in', level: 1 })).toBeVisible();
});

test('any other database problem offers no restore', async ({ page, openApp }) => {
  await openApp({ databaseHealth: 'error' });
  await expect(
    page.getByRole('heading', { name: 'The app cannot open its database' }),
  ).toBeVisible();
  await expect(page.getByRole('button', { name: 'Choose backup file…' })).toHaveCount(0);
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  test(`the restore steps fit ${size.width} x ${size.height}`, async ({ page, openApp }) => {
    await page.setViewportSize(size);
    await openApp({ textSize: 'larger' });
    await logIn(page, ADMIN);
    await openBackup(page);
    await checkBackup(page);
    await expect(dialog(page)).toBeVisible();
    await expectFitsWidth(page);
    await expectNoWindowScroll(page);
    const cut = await dialog(page).evaluate((element) => element.scrollWidth - element.clientWidth);
    expect(cut, 'text past the edge of the dialog').toBeLessThanOrEqual(0);
    const box = await dialog(page).boundingBox();
    expect(box!.y).toBeGreaterThanOrEqual(0);
    expect(box!.y + box!.height).toBeLessThanOrEqual(size.height);
  });
}
