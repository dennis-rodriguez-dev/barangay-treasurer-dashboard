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
  type MockConfig,
} from './fixtures';
import type { Page } from '@playwright/test';

// The Bank credits tab and the Cashbook page (M3-05 and M3-06, decision 0017). The amounts and
// rules come from Rust; the stand-in mimics them. The rules are tested in Rust
// (crates/storage/tests/cashbook.rs and cashbook_commands.rs).

/** An RCD of ₱350.00, ₱1,000.00 on hand and ₱50,000.00 in the bank at the start. */
const READY: MockConfig = {
  collectionsReady: true,
  receipts: 7,
  rcdPosted: true,
  depositsReady: true,
  startMonth: 11,
  barangayName: 'Barangay Synthetic',
  treasurerName: 'Tess Treasurer',
};

async function openPage(page: Page, name: string) {
  await page
    .getByRole('navigation', { name: 'Main menu' })
    .getByRole('link', { name, exact: true })
    .click();
  await expect(page.getByRole('heading', { name, level: 1 })).toBeVisible();
}

async function openCredits(page: Page) {
  await openPage(page, 'Deposits');
  await page.getByRole('tab', { name: 'Bank credits' }).click();
  await expect(page.getByRole('region', { name: 'Bank credits' })).toBeVisible();
}

const confirmDialog = (page: Page) => page.getByRole('dialog', { name: 'Post this bank credit?' });

/** Fills in a credit of ₱100,000.00, up to the summary. */
async function prepare(page: Page, reference = 'CM-1') {
  await page.getByRole('button', { name: 'Record a bank credit' }).click();
  await field(page, 'Bank reference').fill(reference);
  await field(page, 'From').fill('National Tax Allotment');
  const line = page.getByRole('group', { name: 'Line 1' });
  await line.getByLabel('Credited for').selectOption({ index: 1 });
  await line.getByLabel('Amount').fill('100,000');
  await page.getByRole('button', { name: 'Check and continue' }).click();
}

async function post(page: Page) {
  await prepare(page);
  await confirmDialog(page).getByRole('button', { name: 'Post' }).click();
  await expect(confirmDialog(page)).toBeHidden();
}

/** The four figures above the open book. */
async function expectFigures(page: Page, figures: string[]) {
  await expect(page.locator('dd')).toHaveText(figures);
}

test('the Treasurer posts a bank credit by keyboard, and it is in cash in bank only', async ({
  page,
  openApp,
}) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openCredits(page);
  await page.getByRole('button', { name: 'Record a bank credit' }).press('Enter');
  await expect(page.getByRole('heading', { name: 'Record a bank credit' })).toBeFocused();
  await expect(page.getByRole('combobox', { name: 'Bank account' })).toHaveValue('1');
  await page.getByRole('button', { name: 'Check and continue' }).press('Enter');
  await expect(page.getByRole('alert')).toContainText('The bank reference is not valid');

  await field(page, 'Bank reference').fill('CM-1');
  await field(page, 'From').fill('National Tax Allotment');
  await page.getByRole('button', { name: 'Add another line' }).press('Enter');
  for (const [index, amount] of ['99,999.95', '0.05'].entries()) {
    const line = page.getByRole('group', { name: `Line ${index + 1}` });
    await line.getByLabel('Credited for').selectOption({ index: index + 1 });
    await line.getByLabel('Amount').fill(amount);
  }
  await field(page, 'Bank reference').press('Enter');
  const dialog = confirmDialog(page);
  for (const text of ['Synthetic Bank 00-1234-5', '₱99,999.95', '₱0.05', '₱100,000.00']) {
    await expect(dialog).toContainText(text);
  }
  // Enter by habit posts nothing.
  await expect(dialog.getByRole('button', { name: 'Go back' })).toBeFocused();
  expect(await calls(page)).not.toContain('post_bank_credit');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect(page.getByText('The bank credit of ₱100,000.00 was posted.')).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Bank credit CM-1: Posted' })).toBeFocused();
  await expect(page.getByRole('button', { name: /Edit|Delete/ })).toHaveCount(0);

  await openPage(page, 'Cashbook');
  await expectFigures(page, ['₱1,000.00', '₱350.00', '₱0.00', '₱1,350.00']);
  await expect(page.getByText('National Tax Allotment')).toHaveCount(0);
  await page.getByRole('tab', { name: 'Cash in treasury' }).press('ArrowRight');
  await expectFigures(page, ['₱50,000.00', '₱100,000.00', '₱0.00', '₱150,000.00']);
  await expect(page.getByRole('row', { name: /National Tax Allotment/ })).toContainText('CM-1');
  await expect(page.getByText('this can differ from the bank statement')).toBeVisible();
});

test('the same credit is refused twice, and cancelling takes it out of the book', async ({
  page,
  openApp,
}) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openCredits(page);
  await post(page);
  await page.getByRole('button', { name: 'Back to the list' }).click();
  await prepare(page);
  await expect(page.getByRole('alert')).toContainText('already recorded');
  await expect(field(page, 'Bank reference')).toHaveValue('CM-1');
  await page.getByRole('button', { name: 'Back to the list' }).click();

  await page.getByRole('button', { name: 'Open CM-1' }).click();
  await page.getByRole('button', { name: 'Cancel this credit' }).click();
  const dialog = page.getByRole('dialog', { name: 'Cancel bank credit CM-1?' });
  await expect(field(page, 'Reason')).toBeFocused();
  await field(page, 'Reason').press('Enter');
  await expect(dialog.getByRole('alert')).toContainText('The reason is not valid');
  await field(page, 'Reason').fill('Wrong amount');
  await field(page, 'Reason').press('Enter');
  await expect(dialog).toBeHidden();
  await expect(page.getByText('Bank credit CM-1 was cancelled.')).toBeVisible();

  // It stays readable.
  await page.getByRole('button', { name: 'Open CM-1' }).click();
  await expect(page.getByText('Reason: Wrong amount')).toBeVisible();
  await expect(page.getByRole('region', { name: 'What it is for' })).toContainText('₱100,000.00');
  await expect(page.getByRole('button', { name: 'Cancel this credit' })).toHaveCount(0);

  await openPage(page, 'Cashbook');
  await page.getByRole('tab', { name: 'Cash in bank' }).click();
  await expectFigures(page, ['₱50,000.00', '₱0.00', '₱0.00', '₱50,000.00']);
  await expect(page.getByText('Nothing was posted in this month.')).toBeVisible();
});

test('bank credits are listed a page at a time', async ({ page, openApp }) => {
  await openApp({ ...READY, bankCredits: 60 });
  await logIn(page, TREASURER);
  await openCredits(page);
  const pages = page.getByRole('navigation', { name: 'Bank credit pages' });
  await expect(pages).toContainText('Page 1 of 2 (60 bank credits)');
  await expect(page.getByRole('button', { name: 'Open CM-160' })).toBeVisible();
  await pages.getByRole('button', { name: 'Older' }).click();
  await expect(page.getByRole('button', { name: 'Open CM-101' })).toBeVisible();
});

test('a deposit moves the same amount from cash in treasury to cash in bank', async ({
  page,
  openApp,
}) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openPage(page, 'Deposits');
  await page.getByRole('button', { name: 'Record a deposit' }).click();
  await page.getByRole('checkbox', { name: 'Old collections, Cash' }).check();
  await page.getByRole('checkbox', { name: 'RCD 2026-12-0001, Cash' }).check();
  await field(page, 'Deposit slip reference').fill('DS-1');
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Post' }).click();
  await expect(page.getByText('The deposit of ₱1,300.00 was posted.')).toBeVisible();

  await openPage(page, 'Cashbook');
  await expect(page.getByLabel('Month')).toHaveValue('12');
  await expectFigures(page, ['₱1,000.00', '₱350.00', '₱1,300.00', '₱50.00']);
  const treasury = page.getByRole('region', { name: 'Cash in treasury, December 2026' });
  await expect(treasury.getByRole('row')).toHaveCount(3);
  await expect(treasury.getByRole('row', { name: /2026-12-0001/ })).toContainText('₱1,350.00');
  await expect(treasury.getByRole('row', { name: /DS-1/ })).toContainText('₱1,300.00');
  await page.getByRole('tab', { name: 'Cash in bank' }).click();
  await expectFigures(page, ['₱50,000.00', '₱1,300.00', '₱0.00', '₱51,300.00']);

  // The month stays chosen between the two books.
  await page.getByLabel('Month').selectOption({ label: 'November 2026' });
  await expectFigures(page, ['₱50,000.00', '₱0.00', '₱0.00', '₱50,000.00']);
  await page.getByRole('tab', { name: 'Cash in treasury' }).click();
  await expect(page.getByLabel('Month')).toHaveValue('11');
  await expectFigures(page, ['₱1,000.00', '₱0.00', '₱0.00', '₱1,000.00']);
});

test('receipts not in an RCD are noted above cash in treasury', async ({ page, openApp }) => {
  await openApp({ ...READY, rcdPosted: false });
  await logIn(page, TREASURER);
  await openPage(page, 'Cashbook');
  await expect(page.getByText('7 receipts, ₱350.00 in all, are not in an RCD')).toBeVisible();
  await expectFigures(page, ['₱1,000.00', '₱0.00', '₱0.00', '₱1,000.00']);
  await page.getByRole('tab', { name: 'Cash in bank' }).click();
  await expect(page.getByText('in an RCD')).toHaveCount(0);
});

test('the Administrator reads both cashbooks and can type or post nothing', async ({
  page,
  openApp,
}) => {
  await openApp(READY);
  await logIn(page, ADMIN);
  await openPage(page, 'Cashbook');
  await expectFigures(page, ['₱1,000.00', '₱350.00', '₱0.00', '₱1,350.00']);
  await page.getByRole('tab', { name: 'Cash in bank' }).click();
  await expectFigures(page, ['₱50,000.00', '₱0.00', '₱0.00', '₱50,000.00']);
  await expect(page.getByRole('main').getByRole('textbox')).toHaveCount(0);
  await expect(page.getByRole('main').getByRole('button')).toHaveCount(0);
  await expect(page.getByRole('link', { name: 'Deposits' })).toHaveCount(0);
  const used = (await calls(page)).filter((name) => /cashbook|credit|deposit/.test(name));
  expect(new Set(used)).toEqual(new Set(['get_cashbook_form', 'get_cashbook']));
});

test('before the opening balances both pages say what to do first', async ({ page, openApp }) => {
  await openApp({ collectionsReady: true });
  await logIn(page, TREASURER);
  await openPage(page, 'Cashbook');
  await expect(page.getByText('saves the opening balances first')).toBeVisible();
  await expect(page.getByLabel('Month')).toHaveCount(0);
  await expect(page.getByText('Loading')).toHaveCount(0);
  await openPage(page, 'Deposits');
  await page.getByRole('tab', { name: 'Bank credits' }).click();
  await expect(page.getByText('Add a bank account first')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Record a bank credit' })).toHaveCount(0);
});

test('a cashbook that cannot be read shows no old figures', async ({ page, openApp }) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openPage(page, 'Cashbook');
  await expectFigures(page, ['₱1,000.00', '₱350.00', '₱0.00', '₱1,350.00']);
  await failNext(page, 'get_cashbook', 'The cashbook could not be read.');
  await page.getByLabel('Month').selectOption({ label: 'November 2026' });
  await expect(page.getByRole('alert')).toContainText('could not be read');
  await expect(page.locator('dd')).toHaveCount(0);
});

test('an ended session posts no bank credit', async ({ page, openApp }) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openCredits(page);
  await prepare(page);
  await expect(confirmDialog(page)).toBeVisible();
  await expireSession(page);
  await confirmDialog(page).getByRole('button', { name: 'Post' }).click();
  await expect(page.getByRole('button', { name: 'Unlock' })).toBeVisible();
});

test('a read-only session shows why no credit was saved', async ({ page, openApp }) => {
  await openApp({ ...READY, auditBroken: true });
  await logIn(page, TREASURER);
  await openCredits(page);
  await prepare(page);
  await confirmDialog(page).getByRole('button', { name: 'Post' }).click();
  await expect(confirmDialog(page).getByRole('alert')).toContainText('The change was not saved');
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  test(`the cashbook and bank credits fit ${size.width} x ${size.height} with larger text`, async ({
    page,
    openApp,
  }) => {
    const fits = async (name: string) => {
      await expectFitsWidth(page);
      await expectNoWindowScroll(page);
      if (!process.env.BTD_SHOTS) return;
      await page.screenshot({ path: `${process.env.BTD_SHOTS}/${name}-${size.width}.png` });
    };
    await page.setViewportSize(size);
    await openApp({ ...READY, bankCredits: 60, textSize: 'larger' });
    await logIn(page, TREASURER);
    await openPage(page, 'Cashbook');
    await expectFigures(page, ['₱1,000.00', '₱350.00', '₱0.00', '₱1,350.00']);
    await fits('cashbook-treasury');
    await page.getByRole('tab', { name: 'Cash in bank' }).click();
    await expect(page.getByText('Closing balance')).toBeInViewport();
    await expectFigures(page, ['₱50,000.00', '₱6,000.00', '₱0.00', '₱56,000.00']);
    await fits('cashbook-bank');
    await openCredits(page);
    await fits('credits-list');
    await prepare(page);
    await expect(
      confirmDialog(page).getByRole('button', { name: 'Post', exact: true }),
    ).toBeInViewport();
    await fits('credits-confirm');
    await confirmDialog(page).getByRole('button', { name: 'Go back' }).click();
    await fits('credits-form');
  });
}
