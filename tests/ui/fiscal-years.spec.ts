import { ADMIN, TREASURER, calls, expect, expectFitsWidth, field, logIn, test } from './fixtures';
import type { Page } from '@playwright/test';

// Fiscal years (M1-10, decision 0010). The periods and dates come from Rust; the stand-in
// mimics them. The rules are tested in Rust (crates/storage/tests/fiscal_years.rs).

async function openFiscalYears(page: Page) {
  await page
    .getByRole('navigation', { name: 'Main menu' })
    .getByRole('link', { name: 'Fiscal years' })
    .click();
  await expect(page.getByRole('heading', { name: 'Fiscal years', level: 1 })).toBeVisible();
}

test('the Treasurer adds a fiscal year by keyboard and sees its 12 open periods', async ({
  page,
  openApp,
}) => {
  await openApp();
  await logIn(page, TREASURER);
  await openFiscalYears(page);
  await expect(page.getByText('No fiscal years yet.')).toBeVisible();

  const add = page.getByRole('button', { name: 'Add fiscal year' });
  await add.focus();
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Add fiscal year' });
  await expect(dialog).toBeVisible();
  const year = field(page, 'Year');
  await expect(year).toBeFocused();
  await expect(year).toHaveValue('2027');
  await year.fill('2026');
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  await expect(page.getByText('Fiscal year 2026 was added with 12 open periods.')).toBeVisible();

  const table = page.getByRole('table');
  await expect(table.getByRole('caption')).toHaveText(
    'Accounting periods of fiscal year 2026, 2026-01-01 to 2026-12-31',
  );
  await expect(table.locator('tbody tr')).toHaveCount(12);
  await expect(table.getByRole('row', { name: /February 2026/ })).toContainText('2026-02-28');
  await expect(table.getByRole('row', { name: /December 2026/ })).toContainText('Open');
  expect(await calls(page)).toEqual(
    expect.arrayContaining(['list_fiscal_years', 'create_fiscal_year']),
  );
});

test('a duplicate or out-of-range year shows the message and keeps the dialog open', async ({
  page,
  openApp,
}) => {
  await openApp({ fiscalYears: [2026] });
  await logIn(page, TREASURER);
  await openFiscalYears(page);
  await page.getByRole('button', { name: 'Add fiscal year' }).click();
  const dialog = page.getByRole('dialog', { name: 'Add fiscal year' });
  const year = field(page, 'Year');
  await year.fill('2026');
  await year.press('Enter');
  await expect(dialog).toContainText('Fiscal year 2026 already exists. Nothing was changed.');
  await year.fill('2030');
  await year.press('Enter');
  await expect(dialog).toContainText('The fiscal year must be between 2000 and 2027.');
  await year.fill('twenty');
  await year.press('Enter');
  await expect(dialog).toContainText('Enter the year as four digits');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('button', { name: 'Add fiscal year' })).toBeFocused();
});

test('the periods of another year can be shown', async ({ page, openApp }) => {
  await openApp({ fiscalYears: [2024, 2025] });
  await logIn(page, TREASURER);
  await openFiscalYears(page);
  const pick = page.getByRole('combobox', { name: 'Show the periods of' });
  await expect(pick).toHaveValue('2025');
  await pick.selectOption('2024');
  await expect(page.getByRole('row', { name: /February 2024/ })).toContainText('2024-02-29');
});

test('the Administrator does not have Fiscal years', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await expect(
    page.getByRole('navigation', { name: 'Main menu' }).getByRole('link', { name: 'Fiscal years' }),
  ).toHaveCount(0);
  await page.evaluate(() => (window.location.hash = '#/fiscal-years'));
  await expect(page.getByRole('heading', { name: "This page isn't available" })).toBeVisible();
  expect(await calls(page)).not.toContain('list_fiscal_years');
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  test(`Fiscal years fits ${size.width} x ${size.height} with larger text`, async ({
    page,
    openApp,
  }) => {
    await page.setViewportSize(size);
    await openApp({ fiscalYears: [2026], textSize: 'larger' });
    await logIn(page, TREASURER);
    await openFiscalYears(page);
    await expect(page.locator('html')).toHaveClass(/text-larger/);
    await expectFitsWidth(page);
    await page.getByRole('button', { name: 'Add fiscal year' }).click();
    await expect(page.getByRole('button', { name: 'Add fiscal year' }).last()).toBeInViewport();
    await expectFitsWidth(page);
  });
}
