import type { Page } from '@playwright/test';
import {
  ADMIN,
  BACKUP_PASSWORD,
  calls,
  expect,
  expectFitsWidth,
  expectNoWindowScroll,
  expireSession,
  failNext,
  field,
  focused,
  logIn,
  test,
  TREASURER,
} from './fixtures';

// M4-02 and M4-03: the Backup page and the last-backup date. The stand-in plays the folder
// window; the real rules are tested in crates/storage/tests/backup.rs.

const LAST = 'Friday, 18 December 2026, 4:30 PM';

async function openBackup(page: Page) {
  await page
    .getByRole('navigation', { name: 'Main menu' })
    .getByRole('link', { name: 'Backup', exact: true })
    .click();
  await expect(page.getByRole('heading', { name: 'Backup', level: 1 })).toBeFocused();
  await expect(page.getByText('Last backup:')).toBeVisible();
}

test('a backup by keyboard, and its date on the page and the dashboard', async ({
  page,
  openApp,
}) => {
  await openApp();
  await logIn(page, TREASURER);
  const welcome = page.getByRole('region', { name: 'Welcome, Tomas Treasurer' });
  await expect(welcome).toContainText('Last backup Never');
  await openBackup(page);
  await expect(page.getByText('Last backup: Never')).toBeVisible();
  await expect(page.getByText('Nobody can recover it')).toBeVisible();

  await page.keyboard.press('Tab');
  expect(await focused(page)).toBe('button:Choose folder…');
  await page.keyboard.press('Enter');
  await expect(page.getByText('E:\\Backups')).toBeVisible();
  await field(page, 'Backup password').focus();
  await page.keyboard.type(BACKUP_PASSWORD);
  await page.keyboard.press('Tab'); // Show
  await page.keyboard.press('Tab');
  await page.keyboard.type(BACKUP_PASSWORD);
  await page.keyboard.press('Enter');

  await expect(page.getByRole('status')).toContainText(
    'BarangayTreasurer-backup-2026-12-18-163000.btdbak',
  );
  await expect(page.getByText(`Last backup: ${LAST}`)).toBeVisible();
  // The passwords are gone from the page.
  await expect(field(page, 'Backup password')).toHaveValue('');
  await expect(field(page, 'Type the backup password again')).toHaveValue('');

  await page.getByRole('link', { name: 'Dashboard', exact: true }).click();
  await expect(welcome).toContainText(LAST);
});

test('what stops a backup before anything is sent', async ({ page, openApp }) => {
  await openApp({ backupPickCancelled: true });
  await logIn(page, ADMIN);
  await openBackup(page);
  const save = page.getByRole('button', { name: 'Back up now' });

  // The folder window was closed without choosing.
  await page.getByRole('button', { name: 'Choose folder…' }).click();
  await expect(page.getByText('No folder chosen yet')).toBeVisible();
  await save.click();
  await expect(page.getByRole('alert')).toHaveText('Choose a folder for the backup first.');
  expect(await calls(page)).not.toContain('create_backup');
});

test('two different passwords and a short one are refused', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await openBackup(page);
  await page.getByRole('button', { name: 'Choose folder…' }).click();
  await expect(page.getByText('E:\\Backups')).toBeVisible();
  const save = page.getByRole('button', { name: 'Back up now' });

  await field(page, 'Backup password').fill(BACKUP_PASSWORD);
  await field(page, 'Type the backup password again').fill('something-else-42');
  await save.click();
  await expect(page.getByText('The two backup passwords are not the same.')).toBeVisible();
  expect(await calls(page)).not.toContain('create_backup');

  await field(page, 'Backup password').fill('elevenchars');
  await field(page, 'Type the backup password again').fill('elevenchars');
  await save.click();
  await expect(page.getByRole('alert')).toContainText('at least 12 characters');
  await expect(page.getByText('Last backup: Never')).toBeVisible();
});

test('a failed backup shows why and clears the passwords', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await openBackup(page);
  await page.getByRole('button', { name: 'Choose folder…' }).click();
  await expect(page.getByText('E:\\Backups')).toBeVisible();
  await failNext(page, 'create_backup', 'No backup was made: there is not enough free space.');
  await field(page, 'Backup password').fill(BACKUP_PASSWORD);
  await field(page, 'Type the backup password again').fill(BACKUP_PASSWORD);
  await page.getByRole('button', { name: 'Back up now' }).click();
  await expect(page.getByRole('alert')).toContainText('not enough free space');
  await expect(field(page, 'Backup password')).toHaveValue('');
  await expect(page.getByText('Last backup: Never')).toBeVisible();
});

test('an ended session on the Backup page shows the Lock screen', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, TREASURER);
  await openBackup(page);
  await expireSession(page);
  await page.getByRole('button', { name: 'Choose folder…' }).click();
  await expect(page.getByRole('heading', { name: 'Screen locked' })).toBeVisible();
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  test(`the Backup page fits ${size.width} x ${size.height}`, async ({ page, openApp }) => {
    await page.setViewportSize(size);
    await openApp({ textSize: 'larger' });
    await logIn(page, ADMIN);
    await openBackup(page);
    await page.getByRole('button', { name: 'Choose folder…' }).click();
    await expect(page.getByText('E:\\Backups')).toBeVisible();
    await expectFitsWidth(page);
    await expectNoWindowScroll(page);
  });
}
