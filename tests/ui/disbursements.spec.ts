import { ADMIN, TREASURER, calls, expect, expectFitsWidth, field, logIn, test } from './fixtures';
import type { Page } from '@playwright/test';

// Vouchers and the check register (M6-04, M6-07, decision 0021). Every amount and refusal comes
// from Rust; the stand-in mimics them. The rules are tested in crates/storage/tests/vouchers.rs
// and disbursements_commands.rs.

const READY = {
  collectionsReady: true,
  depositsReady: true,
  budgetItems: 2,
  treasurerName: 'Tess Treasurer',
};
const FIRST = '5-09-100 Synthetic Expense 1 (GF)';
const SECOND = '5-09-101 Synthetic Expense 2 (GF)';

async function openPage(page: Page, name: string) {
  const menu = page.getByRole('navigation', { name: 'Main menu' });
  await menu.getByRole('link', { name, exact: true }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name, level: 1 })).toBeVisible();
}

async function press(page: Page, name: string) {
  await page.getByRole('button', { name, exact: true }).focus();
  await page.keyboard.press('Enter');
}

/** Tabs to the next field and types `text` in it. */
async function next(page: Page, text: string) {
  await page.keyboard.press('Tab');
  await page.keyboard.type(text);
}

const row = (page: Page, table: string, name: RegExp) =>
  page.getByRole('table', { name: table }).getByRole('row', { name });

/** Fills the form by keyboard alone, from the check number on. */
async function fill(page: Page, check: string, amount: string) {
  await press(page, 'Record a voucher');
  await expect(page.getByRole('heading', { name: 'Record a voucher' })).toBeFocused();
  await field(page, 'Check number').focus();
  await page.keyboard.type(check);
  // The payee is typed, because the directory is empty.
  await page.keyboard.press('Tab');
  await next(page, 'Juan Synthetic');
  await next(page, 'Purok 1');
  await next(page, '123-456-789');
  await next(page, 'Synthetic honorarium');
  await next(page, '5-09-100');
  await next(page, amount);
  await page.keyboard.press('Enter');
}

const dialog = (page: Page, name: string) => page.getByRole('dialog', { name });
const POST = 'Post this voucher and its check?';

async function confirm(page: Page) {
  await expect(page.getByRole('button', { name: 'Go back' })).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect(dialog(page, POST)).toBeHidden();
}

test('the Treasurer posts, finds, corrects and cancels a voucher by keyboard alone', async ({
  page,
  openApp,
}) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openPage(page, 'Disbursements');
  await expect(page.getByText('No vouchers yet.')).toBeVisible();

  await fill(page, '1001', '25.50');
  const summary = dialog(page, POST);
  await expect(summary).toContainText('Juan Synthetic');
  await expect(summary).toContainText(`${FIRST}: ₱25.50`);
  await expect(summary).not.toContainText('Warning');
  await confirm(page);
  const heading = page.getByRole('heading', { name: 'Voucher 2026-12-0001: Posted' });
  await expect(heading).toBeFocused();
  await expect(page.getByText('Voucher 2026-12-0001 was posted.')).toBeVisible();

  // The check is spoiled: a new number, and the old one stays listed.
  await press(page, 'Replace a spoiled check');
  const replace = dialog(page, 'Replace check 1001?');
  await expect(replace).toBeVisible();
  await field(page, 'New check number').focus();
  await page.keyboard.type('1001');
  await next(page, 'Torn');
  await page.keyboard.press('Enter');
  await expect(replace.getByRole('alert')).toContainText('already used by voucher 2026-12-0001');
  await field(page, 'New check number').fill('1002');
  await page.keyboard.press('Enter');
  await expect(replace).toBeHidden();
  await expect(row(page, 'Checks', /1001/)).toContainText('Torn');
  await expect(row(page, 'Checks', /1002/)).toContainText('Issued');

  await press(page, 'Back to the list');
  const search = field(page, 'Search by number, payee, particulars or check');
  await search.focus();
  await page.keyboard.type('1001');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('caption')).toHaveText('Vouchers matching “1001”: 1');
  await press(page, 'Open 2026-12-0001');

  await press(page, 'Cancel this voucher');
  await field(page, 'Reason').focus();
  await page.keyboard.press('Enter');
  const cancel = dialog(page, 'Cancel voucher 2026-12-0001?');
  await expect(cancel.getByRole('alert')).toContainText('it is required');
  await field(page, 'Reason').focus();
  await page.keyboard.type('Wrong payee');
  await page.keyboard.press('Enter');
  await expect(cancel).toBeHidden();
  await expect(
    page.getByRole('heading', { name: 'Voucher 2026-12-0001: Cancelled' }),
  ).toBeFocused();
  await expect(page.getByRole('button', { name: /Cancel this|Replace|Delete|Edit/ })).toHaveCount(
    0,
  );
});

test('a posted voucher is in the SAOB, the bank book and the register at once', async ({
  page,
  openApp,
}) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openPage(page, 'Disbursements');
  await fill(page, '1001', '25.50');
  await confirm(page);

  await page.getByRole('tab', { name: 'Check register' }).click();
  await expect(row(page, 'Check register', /1001/)).toContainText('2026-12-0001');
  await expect(page.getByText('Issued: 1, for ₱25.50. Cancelled: 0.')).toBeVisible();

  await openPage(page, 'Cashbook');
  await page.getByRole('tab', { name: 'Cash in bank' }).click();
  const paid = page.getByRole('row', { name: /Juan Synthetic, 2026-12-0001/ });
  await expect(paid).toContainText('Check 1001');
  await expect(paid).toContainText('₱49,974.50');

  await openPage(page, 'Budget');
  await page.getByRole('tab', { name: 'SAOB' }).click();
  const item = page.getByRole('row', { name: /5-09-100/ });
  await expect(item).toContainText('₱25.50');
  await expect(item).toContainText('₱74.50');
});

test('a refusal keeps what was typed, and a check above the bank balance only warns', async ({
  page,
  openApp,
}) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  // A second bank account, with nothing in it.
  await openPage(page, 'Deposits');
  await page.getByRole('tab', { name: 'Bank accounts' }).click();
  await press(page, 'Add bank account');
  await field(page, 'Bank').fill('Empty Bank');
  await field(page, 'Account number').fill('00-9');
  await field(page, 'Account name').fill('Barangay Synthetic');
  await field(page, 'Account name').press('Enter');
  await expect(page.getByRole('row', { name: /00-9/ })).toBeVisible();

  await openPage(page, 'Disbursements');
  await fill(page, '1001', '100.01');
  await expect(page.getByRole('alert')).toBeVisible();
  await page
    .getByRole('combobox', { name: 'Bank account' })
    .selectOption({ label: 'Empty Bank 00-9' });
  await press(page, 'Check and continue');
  await expect(page.getByRole('alert')).toContainText(`${FIRST} has only ₱100.00 left to obligate`);
  await expect(field(page, 'Particulars')).toHaveValue('Synthetic honorarium');

  await field(page, 'Amount').fill('100');
  await press(page, 'Check and continue');
  await expect(dialog(page, POST)).toContainText('more than the bank book can cover: ₱0.00');
  await confirm(page);
  await expect(page.getByText('Voucher 2026-12-0001 was posted.')).toBeVisible();
});

test('several items make one voucher, and another date brings its own budget', async ({
  page,
  openApp,
}) => {
  await openApp({ ...READY, suppliers: 2 });
  await logIn(page, TREASURER);
  await openPage(page, 'Disbursements');
  await press(page, 'Record a voucher');
  await expect(field(page, 'Payee name')).toHaveCount(0);
  await page.getByRole('combobox', { name: 'Payee' }).selectOption('Synthetic Supplier 02');
  await field(page, 'Check number').fill('77');
  await field(page, 'Particulars').fill('Synthetic supplies');
  const line = (n: number) => page.getByRole('group', { name: `Line ${n}` });
  const choose = (n: number, name: string) =>
    line(n)
      .getByRole('combobox', { name: 'Charged to' })
      .selectOption({ label: `${name}: ₱100.00 left` });
  await choose(1, FIRST);
  await line(1).getByLabel('Amount').fill('10');
  await press(page, 'Add another line');
  await choose(2, SECOND);
  await line(2).getByLabel('Amount').fill('5.25');

  // No budget is posted for 2025, so nothing can be charged there.
  const date = page.getByLabel('Date of the voucher and check');
  const today = await date.inputValue();
  await date.fill('2025-12-10');
  await expect(page.getByText('No budget is posted for 2025.')).toBeVisible();
  await expect(line(1).getByRole('combobox', { name: 'Charged to' })).toHaveValue('0');
  await date.fill(today);
  await expect(page.getByText('No budget is posted')).toHaveCount(0);
  await choose(1, FIRST);
  await choose(2, SECOND);
  await press(page, 'Check and continue');
  await expect(dialog(page, POST)).toContainText('₱15.25');
  await expect(dialog(page, POST)).toContainText('Synthetic Supplier 02');
  await confirm(page);
  await expect(row(page, 'Charged to', /Expense 2/)).toContainText('₱5.25');
});

test('the page says what to set up first', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, TREASURER);
  await openPage(page, 'Disbursements');
  await expect(page.getByText('Add a bank account first')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Record a voucher' })).toHaveCount(0);
});

test('the Administrator reads vouchers and checks and changes nothing', async ({
  page,
  openApp,
}) => {
  await openApp({ ...READY, vouchers: 60 });
  await logIn(page, ADMIN);
  await openPage(page, 'Disbursements');
  await expect(page.getByRole('caption')).toHaveText('Vouchers: 60');
  await expect(page.getByRole('button', { name: 'Record a voucher' })).toHaveCount(0);
  await press(page, 'Older');
  await expect(page.getByText('Page 2 of 2')).toBeVisible();
  await press(page, 'Open 2026-12-0001');
  await expect(page.getByRole('heading', { name: 'Voucher 2026-12-0001: Posted' })).toBeFocused();
  await expect(page.getByRole('button', { name: /Cancel|Replace/ })).toHaveCount(0);

  await page.getByRole('tab', { name: 'Check register' }).click();
  await expect(page.getByText('Issued: 60, for ₱60.00. Cancelled: 0.')).toBeVisible();
  await page.getByRole('combobox', { name: 'Month' }).selectOption({ label: 'December 2026' });
  await expect(page.getByText('Page 1 of 2')).toBeVisible();
  const asked = await calls(page);
  expect(asked).not.toContain('get_voucher_form');
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  test(`Disbursements fits ${size.width} x ${size.height} with larger text`, async ({
    page,
    openApp,
  }) => {
    await page.setViewportSize(size);
    await openApp({ ...READY, vouchers: 60, textSize: 'larger' });
    await logIn(page, TREASURER);
    await openPage(page, 'Disbursements');
    await expect(page.getByRole('caption')).toHaveText('Vouchers: 60');
    await expectFitsWidth(page);
    await fill(page, '1001', '1');
    await expect(page.getByRole('button', { name: 'Go back' })).toBeInViewport();
    await expectFitsWidth(page);
    await confirm(page);
    await expectFitsWidth(page);
    await press(page, 'Replace a spoiled check');
    await expect(page.getByRole('button', { name: 'Replace check' })).toBeInViewport();
    await page.keyboard.press('Escape');
    await page.getByRole('tab', { name: 'Check register' }).click();
    await expect(page.getByText(/^Issued: 61/)).toBeVisible();
    await expectFitsWidth(page);
  });
}
