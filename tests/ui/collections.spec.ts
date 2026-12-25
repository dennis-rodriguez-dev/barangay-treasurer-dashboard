import {
  ADMIN,
  TREASURER,
  calls,
  expect,
  expectFitsWidth,
  expectNoWindowScroll,
  expireSession,
  failNext,
  field,
  logIn,
  test,
} from './fixtures';
import type { Page } from '@playwright/test';

// Collections (M2-02 to M2-04, decision 0015). Numbers, totals and refusals come from Rust; the
// stand-in mimics them. The rules are tested in Rust (crates/storage/tests/receipts.rs).

async function openCollections(page: Page) {
  await page
    .getByRole('navigation', { name: 'Main menu' })
    .getByRole('link', { name: 'Collections' })
    .click();
  await expect(page.getByRole('heading', { name: 'Collections', level: 1 })).toBeVisible();
}

async function openForm(page: Page) {
  await page.getByRole('button', { name: 'Record receipt' }).click();
  await expect(page.getByRole('heading', { name: 'Record a receipt' })).toBeVisible();
}

/** Fills the payor and one line; the number, date and fund are already offered. */
async function fillReceipt(page: Page, payor: string, amount: string) {
  await field(page, 'Payor').fill(payor);
  await page
    .getByLabel('Collected for')
    .selectOption({ label: '4-02-010 Barangay Clearance Fees' });
  await field(page, 'Amount').fill(amount);
}

const confirmDialog = (page: Page) =>
  page.getByRole('dialog', { name: 'Post this official receipt?' });

test('the Treasurer registers a booklet and records a receipt by keyboard', async ({
  page,
  openApp,
}) => {
  await openApp({ fiscalYears: [2026], fundTemplateLoaded: true, accountSeedLoaded: true });
  await logIn(page, TREASURER);
  await openCollections(page);

  // Without a booklet, the form says what to do first.
  await openForm(page);
  await expect(page.getByText('Register an official receipt booklet first')).toBeVisible();
  await page.getByRole('button', { name: 'Back to the list' }).click();

  await page.getByRole('tab', { name: 'Receipts' }).focus();
  await page.keyboard.press('ArrowRight');
  await page.getByRole('button', { name: 'Register booklet' }).focus();
  await page.keyboard.press('Enter');
  await expect(field(page, 'First number')).toBeFocused();
  await page.keyboard.type('0000051');
  await page.keyboard.press('Tab');
  await page.keyboard.type('0000100');
  await page.keyboard.press('Enter');
  await expect(page.getByText('The booklet was registered.')).toBeVisible();
  await expect(page.getByRole('row', { name: /0000051 to 0000100/ })).toContainText('Unused');

  await page.getByRole('tab', { name: 'OR booklets' }).focus();
  await page.keyboard.press('ArrowLeft');
  await openForm(page);
  await expect(field(page, 'Receipt number')).toBeFocused();
  await expect(field(page, 'Receipt number')).toHaveValue('0000051');
  await fillReceipt(page, 'Synthetic Payor', '1,250.5');
  await field(page, 'Amount').press('Enter');

  // Rust's summary comes first; "Go back" has the focus, so Enter by habit posts nothing.
  const dialog = confirmDialog(page);
  await expect(dialog).toContainText('₱1,250.50');
  await expect(dialog).toContainText('4-02-010 Barangay Clearance Fees (GF)');
  await expect(dialog).not.toContainText('Skipped numbers');
  await expect(dialog.getByRole('button', { name: 'Go back' })).toBeFocused();
  expect(await calls(page)).not.toContain('post_receipt');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  await expect(page.getByText('Receipt 0000051 was recorded: ₱1,250.50.')).toBeVisible();

  // The form is ready for the next one.
  await expect(field(page, 'Receipt number')).toHaveValue('0000052');
  await expect(field(page, 'Payor')).toHaveValue('');
  await page.getByRole('button', { name: 'Back to the list' }).click();
  await expect(page.getByRole('row', { name: /0000051/ })).toContainText('Posted');
});

test('a skipped number is shown before posting and stays listed as missing', async ({
  page,
  openApp,
}) => {
  await openApp({ collectionsReady: true });
  await logIn(page, TREASURER);
  await openCollections(page);
  await openForm(page);
  await field(page, 'Receipt number').fill('0000053');
  await fillReceipt(page, 'Synthetic Payor', '50');
  await page.getByRole('button', { name: 'Check and continue' }).click();
  const dialog = confirmDialog(page);
  await expect(dialog).toContainText('Skipped numbers');
  await expect(dialog).toContainText('0000051 to 0000052');
  await dialog.getByRole('button', { name: 'Post' }).click();
  await expect(dialog).toBeHidden();
  await page.getByRole('button', { name: 'Back to the list' }).click();
  await page.getByRole('tab', { name: 'OR booklets' }).click();
  const booklet = page.getByRole('row', { name: /0000051 to 0000200/ });
  await expect(booklet).toContainText('0000051 to 0000052');
  await expect(booklet).toContainText('In use');
  // A used booklet can't be edited, and nothing can be deleted.
  await expect(page.getByRole('button', { name: /^Edit|Delete/ })).toHaveCount(0);
});

test('a refused receipt keeps what was typed', async ({ page, openApp }) => {
  await openApp({ collectionsReady: true, receipts: 1 });
  await logIn(page, TREASURER);
  await openCollections(page);
  await openForm(page);
  await field(page, 'Receipt number').fill('0000051');
  await fillReceipt(page, 'Synthetic Payor', '50');
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await expect(page.getByRole('alert')).toContainText('0000051 is already recorded');
  await expect(field(page, 'Payor')).toHaveValue('Synthetic Payor');
  await expect(confirmDialog(page)).toBeHidden();
  expect(await calls(page)).not.toContain('post_receipt');
});

test('a check payment and a receipt with two lines', async ({ page, openApp }) => {
  await openApp({ collectionsReady: true });
  await logIn(page, TREASURER);
  await openCollections(page);
  await openForm(page);
  await expect(field(page, 'Bank')).toHaveCount(0);
  await page.getByRole('radio', { name: 'Check' }).check();
  await field(page, 'Bank').fill('Sample Bank');
  await field(page, 'Check number').fill('000123');
  await page.getByLabel('Check date').fill('2026-12-18');
  await fillReceipt(page, 'Synthetic Payor', '100.10');
  await page.getByRole('button', { name: 'Add another line' }).click();
  const second = page.getByRole('group', { name: 'Line 2' });
  await second.getByLabel('Collected for').selectOption({ index: 1 });
  await second.getByLabel('Fund').selectOption({ label: 'SK Sangguniang Kabataan' });
  await second.getByLabel('Amount').fill('0.20');
  await page.getByRole('button', { name: 'Check and continue' }).click();
  const dialog = confirmDialog(page);
  await expect(dialog).toContainText('Check 000123, Sample Bank');
  await expect(dialog).toContainText('(SK): ₱0.20');
  await expect(dialog).toContainText('₱100.30');
});

test('a receipt is cancelled with a reason and stays in the list', async ({ page, openApp }) => {
  await openApp({ collectionsReady: true, receipts: 2 });
  await logIn(page, TREASURER);
  await openCollections(page);
  await page.getByRole('button', { name: 'Details of 0000052' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Cancel receipt' }).click();
  const dialog = page.getByRole('dialog', { name: 'Cancel receipt 0000052?' });
  await expect(field(page, 'Reason')).toBeFocused();
  await field(page, 'Reason').press('Enter');
  await expect(dialog.getByRole('alert')).toContainText('The reason is not valid');
  await field(page, 'Reason').fill('Payor left');
  await field(page, 'Reason').press('Enter');
  await expect(dialog).toBeHidden();
  const row = page.getByRole('row', { name: /0000052/ });
  await expect(row).toContainText('Cancelled');
  await expect(row).toContainText('₱0.00');

  await page.getByRole('button', { name: 'Details of 0000052' }).click();
  const detail = page.getByRole('dialog', { name: 'Receipt 0000052: Cancelled' });
  await expect(detail).toContainText('Reason: Payor left');
  await expect(detail).toContainText('no longer counted');
  await expect(detail.getByRole('button')).toHaveText(['Close']);
});

test('a spoiled unused form is recorded as cancelled', async ({ page, openApp }) => {
  await openApp({ collectionsReady: true });
  await logIn(page, TREASURER);
  await openCollections(page);
  await page.getByRole('button', { name: 'Cancel an unused form' }).click();
  const dialog = page.getByRole('dialog', { name: 'Cancel an unused form' });
  await expect(field(page, 'Receipt number')).toHaveValue('0000051');
  await field(page, 'Receipt number').fill('0000052');
  await field(page, 'Reason').fill('Torn');
  await field(page, 'Reason').press('Enter');
  await expect(dialog.getByRole('alert')).toContainText('This skips 0000051');
  await dialog.getByRole('checkbox').check();
  await dialog.getByRole('button', { name: 'Cancel this form' }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('row', { name: /0000052/ })).toContainText('Cancelled');
});

test('a typing mistake is corrected and both entries stay', async ({ page, openApp }) => {
  await openApp({ collectionsReady: true, receipts: 1 });
  await logIn(page, TREASURER);
  await openCollections(page);
  await page.getByRole('button', { name: 'Details of 0000051' }).click();
  await page.getByRole('button', { name: 'Correct a typing mistake' }).click();
  await expect(page.getByRole('heading', { name: 'Correct receipt 0000051' })).toBeVisible();
  await expect(field(page, 'Payor')).toHaveValue('Synthetic Payor 1');
  await expect(field(page, 'Amount')).toHaveValue('50.00');
  await field(page, 'Amount').fill('500');
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await expect(page.getByRole('alert')).toContainText('Type the reason');
  await field(page, 'Reason for the correction').fill('Typed 50 instead of 500');
  await field(page, 'Reason for the correction').press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Save this correction?' });
  await expect(dialog).toContainText('₱500.00');
  await expect(dialog).toContainText('Typed 50 instead of 500');
  await dialog.getByRole('button', { name: 'Post' }).click();
  await expect(page.getByText('Receipt 0000051 was corrected.')).toBeVisible();
  const rows = page.getByRole('row', { name: /0000051/ });
  await expect(rows).toHaveCount(2);
  await expect(rows.nth(0)).toContainText('Posted');
  await expect(rows.nth(1)).toContainText('Replaced');
});

test('a list that fails to reload after a saved change says so on the page', async ({
  page,
  openApp,
}) => {
  await openApp({ collectionsReady: true, receipts: 1 });
  await logIn(page, TREASURER);
  await openCollections(page);
  await page.getByRole('button', { name: 'Details of 0000051' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Cancel receipt' }).click();
  await field(page, 'Reason').fill('Payor left');
  await failNext(page, 'list_receipts', 'Synthetic reload failure.');
  await field(page, 'Reason').press('Enter');
  await expect(page.getByText('Receipt 0000051 was cancelled.')).toBeVisible();
  await expect(page.getByRole('alert')).toHaveText('Synthetic reload failure.');
  await page.getByRole('button', { name: 'Show all' }).click();
  await expect(page.getByRole('alert')).toHaveCount(0);
  await expect(page.getByRole('row', { name: /0000051/ })).toContainText('Cancelled');
});

test('the receipt form stops at the lengths Rust accepts', async ({ page, openApp }) => {
  await openApp({ collectionsReady: true });
  await logIn(page, TREASURER);
  await openCollections(page);
  await openForm(page);
  await page.getByRole('radio', { name: 'Check' }).check();
  await expect(field(page, 'Payor')).toHaveAttribute('maxlength', '100');
  await expect(field(page, 'Bank')).toHaveAttribute('maxlength', '100');
  await expect(field(page, 'Check number')).toHaveAttribute('maxlength', '20');
});

test('receipts are searched, filtered by date and paged', async ({ page, openApp }) => {
  await openApp({ collectionsReady: true, receipts: 60 });
  await logIn(page, TREASURER);
  await openCollections(page);
  await expect(page.getByText('Page 1 of 2 (60 receipts)')).toBeVisible();
  await page.getByRole('button', { name: 'Older' }).click();
  await expect(page.getByText('Page 2 of 2 (60 receipts)')).toBeVisible();
  await page.getByLabel('To').fill('2026-12-10');
  await page.getByRole('button', { name: 'Search' }).click();
  await expect(page.getByText('Page 1 of 1 (5 receipts)')).toBeVisible();
  await field(page, 'Number or payor').fill('0000053');
  await field(page, 'Number or payor').press('Enter');
  await expect(page.getByText('(1 receipts)')).toBeVisible();
  await page.getByRole('button', { name: 'Show all' }).click();
  await expect(page.getByText('(60 receipts)')).toBeVisible();
});

test('an ended session locks the screen and posts nothing', async ({ page, openApp }) => {
  await openApp({ collectionsReady: true });
  await logIn(page, TREASURER);
  await openCollections(page);
  await openForm(page);
  await fillReceipt(page, 'Synthetic Payor', '50');
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await expect(confirmDialog(page)).toBeVisible();
  await expireSession(page);
  await confirmDialog(page).getByRole('button', { name: 'Post' }).click();
  await expect(page.getByRole('button', { name: 'Unlock' })).toBeVisible();
});

test('a read-only session shows why nothing was posted', async ({ page, openApp }) => {
  await openApp({ collectionsReady: true, auditBroken: true });
  await logIn(page, TREASURER);
  await openCollections(page);
  await openForm(page);
  await fillReceipt(page, 'Synthetic Payor', '50');
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await confirmDialog(page).getByRole('button', { name: 'Post' }).click();
  await expect(confirmDialog(page).getByRole('alert')).toContainText('The change was not saved');
});

test('the Administrator does not have Collections', async ({ page, openApp }) => {
  await openApp({ collectionsReady: true });
  await logIn(page, ADMIN);
  await expect(
    page.getByRole('navigation', { name: 'Main menu' }).getByRole('link', { name: 'Collections' }),
  ).toHaveCount(0);
  await page.evaluate(() => (window.location.hash = '#/collections'));
  await expect(page.getByRole('heading', { name: "This page isn't available" })).toBeVisible();
  expect(await calls(page)).not.toContain('list_receipts');
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  test(`Collections fits ${size.width} x ${size.height} with larger text`, async ({
    page,
    openApp,
  }) => {
    await page.setViewportSize(size);
    await openApp({ collectionsReady: true, receipts: 60, textSize: 'larger' });
    await logIn(page, TREASURER);
    await openCollections(page);
    await expect(page.getByText('(60 receipts)')).toBeVisible();
    await expectFitsWidth(page);
    await expectNoWindowScroll(page);
    await page.getByRole('button', { name: 'Details of 0000110' }).click();
    await expect(page.getByRole('button', { name: 'Correct a typing mistake' })).toBeInViewport();
    await expectFitsWidth(page);
    await page.keyboard.press('Escape');

    await openForm(page);
    await page.getByRole('radio', { name: 'Check' }).check();
    await page.getByRole('button', { name: 'Add another line' }).click();
    await expectFitsWidth(page);
    await expectNoWindowScroll(page);
    if (process.env.BTD_SHOTS) {
      await page.screenshot({ path: `${process.env.BTD_SHOTS}/form-${size.width}.png` });
    }
    await page.getByRole('button', { name: 'Back to the list' }).click();
    if (process.env.BTD_SHOTS) {
      await expect(page.getByText('(60 receipts)')).toBeVisible();
      await page.screenshot({ path: `${process.env.BTD_SHOTS}/list-${size.width}.png` });
    }

    await page.getByRole('tab', { name: 'OR booklets' }).click();
    await page.getByRole('button', { name: 'Register booklet' }).click();
    await expect(page.getByRole('button', { name: 'Register', exact: true })).toBeInViewport();
    await expectFitsWidth(page);
  });
}
