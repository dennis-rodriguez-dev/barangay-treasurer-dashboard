import {
  ADMIN,
  ENCODER,
  TEMPORARY_PASSWORD,
  TREASURER,
  calls,
  expect,
  expectFitsWidth,
  field,
  logIn,
  test,
} from './fixtures';
import type { Page } from '@playwright/test';

// Users, audit log and About (M1-13, decision 0011). What may be done to each account, the
// temporary passwords and the role refusals come from Rust; the stand-in mimics them. The rules
// are tested in Rust (crates/storage/tests/user_commands.rs and users_and_roles.rs).

async function openPage(page: Page, name: string) {
  await page.getByRole('navigation', { name: 'Main menu' }).getByRole('link', { name }).click();
  await expect(page.getByRole('heading', { name, level: 1 })).toBeVisible();
}

test('the Administrator adds a Treasurer by keyboard and sees the temporary password once', async ({
  page,
  openApp,
}) => {
  await openApp();
  await logIn(page, ADMIN);
  await openPage(page, 'Users');
  await expect(page.getByRole('row', { name: /admin \(you\)/ })).toBeVisible();

  await page.getByRole('button', { name: 'Add user' }).focus();
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Add user' });
  await expect(field(page, 'Username')).toBeFocused();
  // Only the two assignable roles are offered.
  await expect(dialog.getByRole('combobox', { name: 'Role' }).locator('option')).toHaveText([
    'Administrator',
    'Treasurer',
  ]);
  await field(page, 'Username').fill('maria');
  await field(page, 'Full name').fill('Maria Synthetic');
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();

  const secret = page.getByRole('dialog', { name: 'Hand these over to maria' });
  await expect(secret.getByLabel('Temporary password')).toHaveText(TEMPORARY_PASSWORD);
  await expect(secret.getByRole('button', { name: 'Done' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(secret).toBeHidden();
  await expect(page.getByText(TEMPORARY_PASSWORD)).toHaveCount(0);
  await expect(page.getByRole('row', { name: /maria/ })).toContainText('Must change password');
  expect(await calls(page)).toEqual(expect.arrayContaining(['list_users', 'create_user']));
});

test('a password reset is confirmed first and changes nothing else', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await openPage(page, 'Users');
  // Administrators reset their own password with the recovery code, so no reset is offered.
  await expect(page.getByRole('button', { name: 'Reset password of admin' })).toHaveCount(0);

  await page.getByRole('button', { name: 'Reset password of treasurer' }).click();
  const confirm = page.getByRole('dialog', { name: 'Reset the password of treasurer?' });
  await expect(confirm).toContainText('No financial record is changed.');
  // "Go back" has the focus, so Enter by habit resets nothing.
  await expect(confirm.getByRole('button', { name: 'Go back' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(confirm).toBeHidden();
  expect(await calls(page)).not.toContain('reset_user_password');

  await page.getByRole('button', { name: 'Reset password of treasurer' }).click();
  await confirm.getByRole('button', { name: 'Reset password' }).click();
  const secret = page.getByRole('dialog', { name: 'Hand these over to treasurer' });
  await expect(secret.getByLabel('Temporary password')).toHaveText(TEMPORARY_PASSWORD);
  await secret.getByRole('button', { name: 'Done' }).click();
  await expect(page.getByText('No other record was changed.')).toBeVisible();

  // The Treasurer logs in with the temporary password and must change it first.
  await page.getByRole('button', { name: 'Log out' }).click();
  await logIn(page, { username: 'treasurer', password: TEMPORARY_PASSWORD });
  await expect(field(page, 'Current password')).toBeVisible();
});

test('a role change refused by Rust keeps the dialog open with the reason', async ({
  page,
  openApp,
}) => {
  await openApp();
  await logIn(page, ADMIN);
  await openPage(page, 'Users');
  // The Encoder account was made before decision 0011; it is listed and can be moved.
  await expect(page.getByRole('row', { name: /encoder/ })).toContainText('Encoder');
  await page.getByRole('button', { name: 'Change role of encoder' }).click();
  const dialog = page.getByRole('dialog', { name: 'Change the role of encoder' });
  // Bypass the list as a tampered UI would: Rust refuses the role.
  await dialog.getByRole('combobox', { name: 'Role' }).evaluate((select: HTMLSelectElement) => {
    const option = document.createElement('option');
    option.value = 'viewer';
    option.text = 'Viewer';
    select.add(option);
  });
  await dialog.getByRole('combobox', { name: 'Role' }).selectOption('viewer');
  await dialog.getByRole('button', { name: 'Save role' }).click();
  await expect(dialog.getByRole('alert')).toContainText('cannot be given to an account');

  await dialog.getByRole('combobox', { name: 'Role' }).selectOption('treasurer');
  await dialog.getByRole('button', { name: 'Save role' }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('row', { name: /encoder/ })).toContainText('Treasurer');
});

test('deactivating an account is confirmed and has no delete', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await openPage(page, 'Users');
  await page.getByRole('button', { name: 'Deactivate treasurer' }).click();
  const confirm = page.getByRole('dialog', { name: 'Deactivate treasurer?' });
  await confirm.getByRole('button', { name: 'Deactivate' }).click();
  await expect(confirm).toBeHidden();
  await expect(page.getByRole('row', { name: /treasurer/ })).toContainText('Deactivated');
  await expect(page.getByRole('button', { name: /Delete/ })).toHaveCount(0);
});

test('the Treasurer has no Users page', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, TREASURER);
  await expect(
    page.getByRole('navigation', { name: 'Main menu' }).getByRole('link', { name: 'Users' }),
  ).toHaveCount(0);
  await page.evaluate(() => (window.location.hash = '#/users'));
  await expect(page.getByRole('heading', { name: "This page isn't available" })).toBeVisible();
  expect(await calls(page)).not.toContain('list_users');
});

test('the audit log pages newest first, filters by date and shows details', async ({
  page,
  openApp,
}) => {
  await openApp();
  await logIn(page, TREASURER);
  await openPage(page, 'Audit log');
  await expect(page.getByText('passed its tamper check')).toBeVisible();
  const rows = page.getByRole('table', { name: 'Audit entries' }).locator('tbody tr');
  await expect(rows).toHaveCount(50);
  await expect(rows.first()).toContainText('2026-12-18 08:59:00');
  await expect(page.getByText('Page 1 of 2 (60 entries)')).toBeVisible();
  await page.getByRole('button', { name: 'Older' }).click();
  await expect(page.getByText('Page 2 of 2 (60 entries)')).toBeVisible();
  await expect(rows).toHaveCount(10);
  await expect(page.getByRole('button', { name: 'Older' })).toBeDisabled();

  await page.getByRole('button', { name: 'Details of entry 2' }).click();
  const detail = page.getByRole('dialog', { name: 'Entry 2: funds.update' });
  await expect(detail.getByRole('row', { name: /name/ })).toContainText('New Synthetic Fund');
  await expect(detail.getByRole('button', { name: 'Close' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(detail).toBeHidden();

  await field(page, 'From').fill('2026-12-19');
  await page.getByRole('button', { name: 'Show' }).click();
  await expect(page.getByText('No entries for these dates.')).toBeVisible();
  await expect(page.getByText('Page 1 of 1 (0 entries)')).toBeVisible();

  await field(page, 'To').fill('2026-12-01');
  await page.getByRole('button', { name: 'Show' }).click();
  await expect(page.getByRole('alert')).toContainText('"from" date is after the "to" date');

  await page.getByRole('button', { name: 'All dates' }).click();
  await expect(page.getByText('Page 1 of 2 (60 entries)')).toBeVisible();
  // The viewer only reads.
  const used = await calls(page);
  expect(used.filter((command) => command.startsWith('list_audit_log')).length).toBeGreaterThan(1);
  expect(used.every((command) => !/^(create|update|save|set|reset|deactivate)/.test(command))).toBe(
    true,
  );
});

test('the audit log says when the tamper check failed', async ({ page, openApp }) => {
  await openApp({ auditBroken: true });
  await logIn(page, ADMIN);
  await openPage(page, 'Audit log');
  await expect(page.getByRole('main').getByText('failed its tamper check')).toBeVisible();
});

test('every role has About with the version and the license note', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ENCODER);
  // The Encoder must change the password first.
  await field(page, 'Current password').fill(ENCODER.password);
  await field(page, 'New password').fill('new-synthetic-phrase-42');
  await field(page, 'Type the new password again').fill('new-synthetic-phrase-42');
  await field(page, 'Type the new password again').press('Enter');
  await openPage(page, 'About');
  await expect(page.getByRole('main')).toContainText('0.1.0');
  await expect(page.getByRole('main')).toContainText('Development license, not for sale.');
  await expect(page.getByRole('main')).toContainText('Works fully offline');
  await expect(
    page.getByRole('navigation', { name: 'Main menu' }).getByRole('link', { name: 'Audit log' }),
  ).toHaveCount(0);
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  test(`Users and the audit log fit ${size.width} x ${size.height} with larger text`, async ({
    page,
    openApp,
  }) => {
    await page.setViewportSize(size);
    await openApp({ textSize: 'larger' });
    await logIn(page, ADMIN);
    await openPage(page, 'Users');
    await expect(page.locator('html')).toHaveClass(/text-larger/);
    await expectFitsWidth(page);
    await openPage(page, 'Audit log');
    await expectFitsWidth(page);
  });
}
