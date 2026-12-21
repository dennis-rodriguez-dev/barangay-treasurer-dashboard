import { ADMIN, TREASURER, calls, expect, expectFitsWidth, field, logIn, test } from './fixtures';
import type { Page } from '@playwright/test';

// Chart of accounts (M1-12, decision 0013). Search, classes and the "used" rule come from Rust;
// the stand-in mimics them with a short synthetic list. The rules, including the 200 ms search
// on 5,000 accounts, are tested in Rust (crates/storage/tests/accounts.rs).

async function openAccounts(page: Page) {
  await page
    .getByRole('navigation', { name: 'Main menu' })
    .getByRole('link', { name: 'Chart of accounts' })
    .click();
  await expect(page.getByRole('heading', { name: 'Chart of accounts', level: 1 })).toBeVisible();
}

test('the Treasurer loads the standard list and searches it by keyboard', async ({
  page,
  openApp,
}) => {
  await openApp();
  await logIn(page, TREASURER);
  await openAccounts(page);
  await expect(page.getByText('No accounts yet.')).toBeVisible();
  await expect(page.getByText('provisional until an accountant reviews it')).toBeVisible();

  await page.getByRole('button', { name: 'Load standard account list' }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByText('6 account(s) of the provisional standard list')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Load standard account list' })).toHaveCount(0);
  const table = page.getByRole('table');
  await expect(table.getByRole('caption')).toHaveText('Accounts: 6');

  const searchBox = field(page, 'Search by code or title');
  await searchBox.fill('electricity');
  await searchBox.press('Enter');
  await expect(table.getByRole('caption')).toHaveText('Accounts matching “electricity”: 1 of 6');
  await expect(table.locator('tbody tr')).toHaveCount(1);
  await expect(table.getByRole('row', { name: /5-02-070/ })).toContainText('Expense');

  await searchBox.fill('5-03');
  await searchBox.press('Enter');
  await expect(table.getByRole('row', { name: /Bank Charges/ })).toBeVisible();
  await searchBox.fill('nothing like this');
  await searchBox.press('Enter');
  await expect(page.getByText('No account matches the search.')).toBeVisible();
  expect(await calls(page)).toEqual(expect.arrayContaining(['list_accounts', 'load_account_seed']));
});

test('an account is added, renamed and deactivated by keyboard', async ({ page, openApp }) => {
  await openApp({ accountSeedLoaded: true });
  await logIn(page, TREASURER);
  await openAccounts(page);

  await page.getByRole('button', { name: 'Add account' }).focus();
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Add account' });
  await expect(field(page, 'Code')).toBeFocused();
  await field(page, 'Code').fill('4-09-010');
  await page.getByRole('combobox', { name: 'Class' }).selectOption('income');
  await field(page, 'Title').fill('Synthetic Fees');
  await field(page, 'Title').press('Enter');
  await expect(dialog).toBeHidden();
  await expect(page.getByText('Account 4-09-010 was added.')).toBeVisible();
  await expect(page.getByRole('row', { name: /Synthetic Fees/ })).toContainText('Income');

  await page.getByRole('button', { name: 'Edit 5-02-070' }).click();
  await field(page, 'Title').fill('Electricity');
  await field(page, 'Title').press('Enter');
  await expect(page.getByRole('row', { name: /5-02-070/ })).toContainText('Electricity');

  await page.getByRole('button', { name: 'Deactivate 5-02-070' }).click();
  await expect(page.getByRole('row', { name: /5-02-070/ })).toContainText('Inactive');
  await expect(page.getByRole('button', { name: 'Reactivate 5-02-070' })).toBeVisible();
  await expect(page.getByRole('button', { name: /Delete/ })).toHaveCount(0);
});

test('a duplicate code keeps the dialog open with the message', async ({ page, openApp }) => {
  await openApp({ accountSeedLoaded: true });
  await logIn(page, TREASURER);
  await openAccounts(page);
  await page.getByRole('button', { name: 'Add account' }).click();
  const dialog = page.getByRole('dialog', { name: 'Add account' });
  await field(page, 'Code').fill('5-02-030');
  await field(page, 'Title').fill('Again');
  await field(page, 'Title').press('Enter');
  await expect(dialog).toContainText(
    'The account code 5-02-030 is already used. Nothing was changed.',
  );
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
});

test('a used account shows its code and class as fixed', async ({ page, openApp }) => {
  await openApp({ accountSeedLoaded: true, usedAccounts: ['5-02-030'] });
  await logIn(page, TREASURER);
  await openAccounts(page);
  await page.getByRole('button', { name: 'Edit 5-02-030' }).click();
  const dialog = page.getByRole('dialog', { name: 'Edit account 5-02-030' });
  await expect(dialog).toContainText('Code: 5-02-030 (Expense)');
  await expect(dialog).toContainText('its code and class cannot change');
  await expect(field(page, 'Code')).toHaveCount(0);
  await expect(field(page, 'Title')).toBeFocused();
});

test('the Administrator does not have the Chart of accounts', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await expect(
    page
      .getByRole('navigation', { name: 'Main menu' })
      .getByRole('link', { name: 'Chart of accounts' }),
  ).toHaveCount(0);
  await page.evaluate(() => (window.location.hash = '#/chart-of-accounts'));
  await expect(page.getByRole('heading', { name: "This page isn't available" })).toBeVisible();
  expect(await calls(page)).not.toContain('list_accounts');
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  test(`Chart of accounts fits ${size.width} x ${size.height} with larger text`, async ({
    page,
    openApp,
  }) => {
    await page.setViewportSize(size);
    await openApp({ accountSeedLoaded: true, textSize: 'larger' });
    await logIn(page, TREASURER);
    await openAccounts(page);
    await expect(page.locator('html')).toHaveClass(/text-larger/);
    await expectFitsWidth(page);
    await page.getByRole('button', { name: 'Add account' }).click();
    await expect(page.getByRole('button', { name: 'Add account' }).last()).toBeInViewport();
    await expectFitsWidth(page);
  });
}
