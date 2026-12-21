import type { Page } from '@playwright/test';
import { ADMIN, expect, expectFitsWidth, field, focused, logIn, test } from './fixtures';

async function openGallery(page: Page, openApp: (config?: object) => Promise<void>) {
  await openApp({ galleryInMenu: true });
  await logIn(page, ADMIN);
  await page.getByRole('link', { name: 'Component gallery (development)' }).click();
  await expect(page.getByRole('heading', { name: 'Component gallery' })).toBeVisible();
}

test('the gallery is not available when Rust leaves it out of the menu', async ({
  page,
  openApp,
}) => {
  await openApp();
  await logIn(page, ADMIN);
  await page.evaluate(() => (window.location.hash = '#/component-gallery'));
  await expect(page.getByRole('heading', { name: "This page isn't available" })).toBeVisible();
});

test('the gallery fits 1366 x 768', async ({ page, openApp }) => {
  await openGallery(page, openApp);
  await expectFitsWidth(page);
});

test('peso field: only digits, commas and one decimal point, passed as typed', async ({
  page,
  openApp,
}) => {
  await openGallery(page, openApp);
  const amount = field(page, 'Amount');
  await amount.focus();
  await page.keyboard.type('1a,2b34.5.6-x');
  await expect(amount).toHaveValue('1,234.56');
  await expect(page.getByText('Sent to the command as typed: 1,234.56')).toBeVisible();
  await expect(amount).toHaveAttribute('inputmode', 'decimal');

  // A paste arrives without key-by-key checks and is cleaned afterwards.
  await amount.fill('');
  await amount.evaluate((input: HTMLInputElement) => {
    input.value = 'PHP 2,500.75.9';
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await expect(amount).toHaveValue('2,500.759');
});

test('date field: filled with the keyboard, sent as YYYY-MM-DD', async ({ page, openApp }) => {
  await openGallery(page, openApp);
  const date = field(page, 'Date');
  await date.focus();
  await page.keyboard.type('03152026');
  await expect(date).toHaveValue('2026-03-15');
  await expect(page.getByText('Sent to the command: 2026-03-15')).toBeVisible();
});

test('table: caption, amounts aligned right, scroll area reachable by keyboard, empty text', async ({
  page,
  openApp,
}) => {
  await openGallery(page, openApp);
  const table = page.getByRole('table', { name: 'Sample official receipts' });
  await expect(table.getByRole('columnheader')).toHaveText(['OR number', 'Payor', 'Amount']);
  await expect(table.getByRole('row')).toHaveCount(4);
  const align = await table
    .getByRole('cell', { name: '₱12,000.00' })
    .evaluate((cell) => getComputedStyle(cell).textAlign);
  expect(align).toBe('right');
  const region = page.getByRole('region', { name: 'Sample official receipts' });
  await region.focus();
  await expect(region).toBeFocused();
  await expect(page.getByRole('table', { name: 'An empty table' })).toContainText(
    'No receipts in this period.',
  );
});

test('dialog: opens with the keyboard, keeps the focus inside, Esc closes and returns focus', async ({
  page,
  openApp,
}) => {
  await openGallery(page, openApp);
  const opener = page.getByRole('button', { name: 'Open a dialog' });
  await opener.focus();
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog', { name: 'A dialog' });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Close' })).toBeFocused();
  for (let step = 0; step < 4; step += 1) {
    await page.keyboard.press('Tab');
    const inside = await page.evaluate(
      () => !!document.activeElement?.closest('dialog') || document.activeElement === document.body,
    );
    expect(inside, await focused(page)).toBe(true);
  }
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(opener).toBeFocused();
});

test('confirm-post: Go back has the focus, so Enter posts nothing', async ({ page, openApp }) => {
  await openGallery(page, openApp);
  await page.getByRole('button', { name: 'Post a sample receipt' }).click();
  const dialog = page.getByRole('dialog', { name: 'Post this official receipt?' });
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText('₱500.00');
  await expect(dialog).toContainText("can't be edited or deleted");
  await expect(dialog.getByRole('button', { name: 'Go back' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  await expect(page.getByText('Nothing posted yet.')).toBeVisible();
});

test('confirm-post: Post runs the command; a refusal keeps the dialog open', async ({
  page,
  openApp,
}) => {
  await openGallery(page, openApp);
  await page.getByLabel('Make the next post fail (to see a refusal)').check();
  await page.getByRole('button', { name: 'Post a sample receipt' }).click();
  const dialog = page.getByRole('dialog', { name: 'Post this official receipt?' });
  await dialog.getByRole('button', { name: 'Post', exact: true }).click();
  await expect(dialog.getByRole('alert')).toContainText('Nothing was posted.');
  await expect(dialog).toBeVisible();

  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await page.getByLabel('Make the next post fail (to see a refusal)').uncheck();
  await page.getByRole('button', { name: 'Post a sample receipt' }).click();
  await dialog.getByRole('button', { name: 'Post', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByText('Posted (demo only: nothing was saved).')).toBeVisible();
});

test('tabs: arrow keys, Home and End move between tabs and show each one', async ({
  page,
  openApp,
}) => {
  await openGallery(page, openApp);
  const tablist = page.getByRole('tablist', { name: 'Sample tabs' });
  const tab = (name: string) => tablist.getByRole('tab', { name });
  await tab('First tab').focus();
  await expect(tab('First tab')).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('ArrowRight');
  await expect(tab('Second tab')).toBeFocused();
  await expect(tab('Second tab')).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByText('Showing the second tab.')).toBeVisible();
  await page.keyboard.press('End');
  await expect(tab('Third tab')).toBeFocused();
  await page.keyboard.press('ArrowRight');
  await expect(tab('First tab')).toBeFocused();
  await page.keyboard.press('ArrowLeft');
  await expect(tab('Third tab')).toBeFocused();
  await page.keyboard.press('Home');
  await expect(tab('First tab')).toHaveAttribute('aria-selected', 'true');
  // Only the selected tab is in the Tab order.
  await expect(tab('Second tab')).toHaveAttribute('tabindex', '-1');
  await expect(page.getByRole('tabpanel')).toContainText('Showing the first tab.');
});
