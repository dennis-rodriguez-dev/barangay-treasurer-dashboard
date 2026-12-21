import { TEMPORARY_PASSWORD, calls, expect, expectFitsWidth, field, test } from './fixtures';
import type { Page } from '@playwright/test';

// First-run setup wizard (M1-14, decision 0014). Rust refuses setup once an Administrator exists
// and saves the profile and the Administrator in one write; the stand-in only mimics the replies.
// The rules are tested in Rust (crates/storage/tests/first_run_setup.rs).

const ADMIN_PASSWORD = 'new-synthetic-phrase-42';

async function fillProfile(page: Page, name = 'Barangay Synthetic') {
  await expect(page.getByRole('heading', { name: 'Barangay profile', level: 1 })).toBeVisible();
  await expect(field(page, 'Barangay name')).toBeFocused();
  await page.keyboard.type(name);
  for (const [label, value] of [
    ['City or municipality', 'Sample City'],
    ['Province', 'Sample Province'],
    ['Region', 'Sample Region'],
  ]) {
    await field(page, label).fill(value);
  }
  await field(page, 'Region').press('Enter');
}

async function fillAdministrator(page: Page) {
  await expect(
    page.getByRole('heading', { name: 'Administrator account', level: 1 }),
  ).toBeVisible();
  await expect(field(page, 'Full name')).toBeFocused();
  await page.keyboard.type('Ana Synthetic');
  await field(page, 'Username').fill('admin');
  await field(page, 'Password').fill(ADMIN_PASSWORD);
  await field(page, 'Type the password again').fill(ADMIN_PASSWORD);
  await field(page, 'Type the password again').press('Enter');
}

test('the owner sets up the app by keyboard, from Welcome to the dashboard', async ({
  page,
  openApp,
}) => {
  await openApp({ setupNeeded: true });
  await expect(page.getByRole('heading', { name: 'Welcome', level: 1 })).toBeVisible();
  await expect(page.getByText('There is no master password.')).toBeVisible();
  await page.getByRole('button', { name: 'Start setup' }).focus();
  await page.keyboard.press('Enter');
  await fillProfile(page);
  await fillAdministrator(page);

  // The recovery code is shown once; Continue waits for the printed-and-sealed box.
  await expect(page.getByRole('heading', { name: 'Recovery code', level: 1 })).toBeVisible();
  await expect(page.getByLabel('Recovery code to print')).toHaveText('SETUP-0AB12-CD34E-FG56H');
  await expect(page.getByRole('button', { name: 'Continue' })).toBeDisabled();
  await page.getByRole('checkbox', { name: /I have printed this code/ }).check();
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByText('SETUP-0AB12-CD34E-FG56H')).toHaveCount(0);

  await expect(page.getByRole('heading', { name: 'Treasurer account', level: 1 })).toBeVisible();
  await expect(field(page, 'Full name')).toBeFocused();
  await page.keyboard.type('Tomas Synthetic');
  await field(page, 'Username').fill('treasurer2');
  await field(page, 'Username').press('Enter');

  await expect(page.getByRole('heading', { name: 'Setup is complete', level: 1 })).toBeVisible();
  await expect(page.getByLabel('Temporary password')).toHaveText(TEMPORARY_PASSWORD);
  await page.getByRole('button', { name: 'Go to the dashboard' }).click();
  await expect(page.getByRole('heading', { name: 'Dashboard', level: 1 })).toBeVisible();
  await expect(page.getByRole('banner')).toContainText('Barangay Synthetic');
  await expect(page.getByText(TEMPORARY_PASSWORD)).toHaveCount(0);
  expect(await calls(page)).toEqual(
    expect.arrayContaining(['complete_first_run_setup', 'create_user']),
  );
  // The typed password never reached the console or the address.
  expect(page.url()).not.toContain(ADMIN_PASSWORD);
});

test('a refusal from Rust keeps the wizard on its step, and Back keeps what was typed', async ({
  page,
  openApp,
}) => {
  await openApp({ setupNeeded: true });
  await page.getByRole('button', { name: 'Start setup' }).click();
  await fillProfile(page, ' ');
  await fillAdministrator(page);
  await expect(page.getByRole('alert')).toContainText('barangay name is not valid');
  await expect(
    page.getByRole('heading', { name: 'Administrator account', level: 1 }),
  ).toBeVisible();
  // The typed passwords are cleared after sending.
  await expect(field(page, 'Password')).toHaveValue('');
  await page.getByRole('button', { name: 'Back' }).click();
  await expect(field(page, 'City or municipality')).toHaveValue('Sample City');
});

test('mismatched passwords are caught before anything is sent', async ({ page, openApp }) => {
  await openApp({ setupNeeded: true });
  await page.getByRole('button', { name: 'Start setup' }).click();
  await fillProfile(page);
  await field(page, 'Full name').fill('Ana Synthetic');
  await field(page, 'Username').fill('admin');
  await field(page, 'Password').fill(ADMIN_PASSWORD);
  await field(page, 'Type the password again').fill('something-else-42');
  await field(page, 'Type the password again').press('Enter');
  await expect(page.getByText('The two passwords are not the same.')).toBeVisible();
  expect(await calls(page)).not.toContain('complete_first_run_setup');
});

test('the wizard is not offered once the app is set up', async ({ page, openApp }) => {
  await openApp();
  await expect(page.getByRole('heading', { name: 'Log in' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Welcome' })).toHaveCount(0);
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  test(`the wizard fits ${size.width} x ${size.height}`, async ({ page, openApp }) => {
    await page.setViewportSize(size);
    await openApp({ setupNeeded: true });
    await expectFitsWidth(page);
    await page.getByRole('button', { name: 'Start setup' }).click();
    await expectFitsWidth(page);
    await fillProfile(page);
    await expectFitsWidth(page);
    await expect(page.getByRole('button', { name: 'Save and continue' })).toBeVisible();
  });
}
