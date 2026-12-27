import { ADMIN, TREASURER, calls, expect, expectFitsWidth, field, logIn, test } from './fixtures';
import type { Page } from '@playwright/test';

// The suppliers directory (M6-02, decision 0021). Search and the name rules come from Rust; the
// stand-in mimics them. The rules are tested in crates/storage/tests/suppliers.rs.

function menuLink(page: Page) {
  return page
    .getByRole('navigation', { name: 'Main menu' })
    .getByRole('link', { name: 'Suppliers' });
}

async function openSuppliers(page: Page) {
  await menuLink(page).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Suppliers', level: 1 })).toBeVisible();
}

async function press(page: Page, name: string) {
  await page.getByRole('button', { name, exact: true }).focus();
  await page.keyboard.press('Enter');
}

async function add(page: Page, name: string, tin = '') {
  await press(page, 'Add supplier');
  await expect(field(page, 'Name')).toBeFocused();
  await page.keyboard.type(name);
  await page.keyboard.press('Tab');
  await page.keyboard.type('Synthetic Street');
  await page.keyboard.press('Tab');
  await page.keyboard.type(tin);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog', { name: 'Add supplier' })).toBeHidden();
  await expect(page.getByText(`${name} was added.`)).toBeVisible();
}

test('the Treasurer adds, finds, edits and deactivates suppliers by keyboard alone', async ({
  page,
  openApp,
}) => {
  await openApp();
  await logIn(page, TREASURER);
  await openSuppliers(page);
  await expect(page.getByText('No suppliers yet.')).toBeVisible();

  await add(page, 'Synthetic Store', '111-222-333');
  await add(page, 'Another Shop');
  const table = page.getByRole('table');
  await expect(table.getByRole('caption')).toHaveText('Suppliers: 2');

  const searchBox = field(page, 'Search by name or TIN');
  await searchBox.focus();
  await page.keyboard.type('222');
  await page.keyboard.press('Enter');
  await expect(table.getByRole('caption')).toHaveText('Suppliers matching “222”: 1 of 2');
  await expect(table.getByRole('row', { name: /Synthetic Store/ })).toContainText('111-222-333');

  await press(page, 'Edit Synthetic Store');
  await expect(field(page, 'Name')).toHaveValue('Synthetic Store');
  await field(page, 'Name').fill('Renamed Store');
  await page.keyboard.press('Enter');
  await expect(page.getByText('Renamed Store was saved.')).toBeVisible();

  await press(page, 'Deactivate Renamed Store');
  await expect(table.getByRole('row', { name: /Renamed Store/ })).toContainText('Inactive');
  await expect(page.getByRole('button', { name: 'Reactivate Renamed Store' })).toBeVisible();
  await expect(page.getByRole('button', { name: /Delete/ })).toHaveCount(0);

  await searchBox.fill('nothing like this');
  await searchBox.press('Enter');
  await expect(page.getByText('No supplier matches the search.')).toBeVisible();
});

test('a repeated name keeps the dialog open with what was typed', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, TREASURER);
  await openSuppliers(page);
  await add(page, 'Synthetic Store');
  await press(page, 'Add supplier');
  const dialog = page.getByRole('dialog', { name: 'Add supplier' });
  await field(page, 'Name').fill('SYNTHETIC STORE');
  await field(page, 'Name').press('Enter');
  await expect(dialog).toContainText('A supplier with this name is already in the directory.');
  await expect(field(page, 'Name')).toHaveValue('SYNTHETIC STORE');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
});

test('the Administrator does not have the Suppliers page', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await expect(page.getByRole('heading', { name: 'Dashboard', level: 1 })).toBeVisible();
  await expect(menuLink(page)).toHaveCount(0);
  await page.evaluate(() => (window.location.hash = '#/suppliers'));
  await expect(page.getByRole('heading', { name: "This page isn't available" })).toBeVisible();
  expect(await calls(page)).not.toContain('list_suppliers');
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  test(`Suppliers fits ${size.width} x ${size.height} with larger text`, async ({
    page,
    openApp,
  }) => {
    await page.setViewportSize(size);
    await openApp({ textSize: 'larger' });
    await logIn(page, TREASURER);
    await openSuppliers(page);
    await add(page, 'Synthetic Trading and General Merchandise of the Poblacion', '111-222-333');
    await expectFitsWidth(page);
    await press(page, 'Add supplier');
    await expect(page.getByRole('button', { name: 'Add supplier' }).last()).toBeInViewport();
    await expectFitsWidth(page);
  });
}
