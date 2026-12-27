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

// The Budget page (M5-02, M5-03, decision 0020). The amounts and rules come from Rust; the
// stand-in mimics them. The rules are tested in Rust (budget.rs and budget_commands.rs in
// crates/storage/tests).

const READY = { collectionsReady: true };

async function openBudget(page: Page) {
  await page
    .getByRole('navigation', { name: 'Main menu' })
    .getByRole('link', { name: 'Budget', exact: true })
    .click();
  await expect(page.getByRole('heading', { name: 'Budget', level: 1 })).toBeVisible();
}

async function start(page: Page) {
  await openBudget(page);
  await page.getByRole('button', { name: 'Start the annual budget' }).press('Enter');
  await expect(page.getByRole('heading', { name: 'Annual budget for 2026: draft' })).toBeFocused();
}

const account = (page: Page) => page.getByRole('combobox', { name: 'Expense account' });
const drafted = (page: Page) => page.getByRole('region', { name: 'Items in this draft' });
const confirmDialog = (page: Page) =>
  page.getByRole('dialog', { name: 'Post the annual budget for 2026?' });

/** Types an item and presses Enter in its amount. */
async function add(page: Page, expenseClass: string, code: string, amount: string) {
  await page.getByRole('combobox', { name: 'Class' }).selectOption({ label: expenseClass });
  await account(page).selectOption({ label: code });
  await field(page, 'Amount').fill(amount);
  await field(page, 'Amount').press('Enter');
}

const OPERATING = 'Maintenance and Other Operating Expenses';

/** Adds ₱1,234.50 of supplies and ₱500.00 of equipment, and the ordinance. */
async function fill(page: Page) {
  await add(page, OPERATING, '5-02-030 Office Supplies Expenses', '1,234.50');
  await expect(page.getByText('The item was added.')).toBeVisible();
  await expect(account(page)).toBeFocused();
  await add(page, 'Capital Outlay', '5-04-020 Machinery and Equipment', '500');
  await expect(page.getByText('Total of the draft: ₱1,734.50')).toBeVisible();
  await field(page, 'Ordinance number').fill('Ordinance No. 1');
  await page.getByLabel('Ordinance date').fill('2025-10-15');
}

async function post(page: Page) {
  await page.getByRole('button', { name: 'Check and continue' }).press('Enter');
  const dialog = confirmDialog(page);
  await expect(dialog.getByRole('button', { name: 'Go back' })).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Annual budget for 2026: Posted' })).toBeFocused();
}

test('the Treasurer drafts and posts a budget by keyboard, and it is final', async ({
  page,
  openApp,
}) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await start(page);
  await page.getByRole('button', { name: 'Check and continue' }).press('Enter');
  await expect(page.getByRole('alert')).toContainText('add at least one item');
  await fill(page);
  await page.getByRole('button', { name: 'Check and continue' }).press('Enter');
  const dialog = confirmDialog(page);
  for (const text of ['Ordinance No. 1', '2025-10-15', '₱1,234.50', '₱500.00', '₱1,734.50']) {
    await expect(dialog).toContainText(text);
  }
  // Enter by habit posts nothing.
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  expect(await calls(page)).not.toContain('post_budget');
  await post(page);
  await expect(page.getByText('The budget of ₱1,734.50 was posted.')).toBeVisible();
  await expect(page.getByRole('button', { name: /Edit|Remove|Discard|Delete/ })).toHaveCount(0);

  await page.getByRole('button', { name: 'Back to the budget' }).press('Enter');
  await expect(page.getByRole('heading', { name: 'Budget for 2026: ₱1,734.50' })).toBeFocused();
  await expect(page.getByRole('button', { name: 'Start the annual budget' })).toHaveCount(0);
  const classes = page.getByRole('region', { name: 'Total by class' });
  await expect(classes.getByRole('row', { name: /Capital Outlay/ })).toContainText('₱500.00');
  await expect(page.getByRole('region', { name: 'Total by fund' })).toContainText('₱1,734.50');
});

test('a draft is kept, counts nowhere, and its items are changed and removed', async ({
  page,
  openApp,
}) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await start(page);
  await fill(page);
  await add(page, OPERATING, '5-02-030 Office Supplies Expenses', '1');
  await expect(page.getByRole('alert')).toContainText('already in the budget');
  await expect(field(page, 'Amount')).toHaveValue('1');
  // A typed item is never left out silently.
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await expect(page.getByText('An item is typed but not saved.')).toBeVisible();
  await page.getByRole('button', { name: 'Clear' }).click();

  await page.getByRole('button', { name: 'Edit 5-02-030 Office Supplies Expenses, GF' }).click();
  await expect(field(page, 'Amount')).toHaveValue('1,234.50');
  await field(page, 'Amount').fill('2,000.05');
  await page.getByRole('button', { name: 'Save item' }).click();
  await expect(page.getByText('Total of the draft: ₱2,500.05')).toBeVisible();
  await page.getByRole('button', { name: 'Remove 5-04-020 Machinery and Equipment, GF' }).click();
  await expect(page.getByText('Total of the draft: ₱2,000.05')).toBeVisible();
  await expect(drafted(page).getByRole('row')).toHaveCount(2);

  await page.getByRole('button', { name: 'Back to the budget' }).click();
  await expect(page.getByRole('heading', { name: 'Budget for 2026: ₱0.00' })).toBeFocused();
  await expect(page.getByText('No budget is posted for this year.')).toBeVisible();
  // The ordinance was saved on the way out.
  await page.getByRole('button', { name: 'Open Ordinance No. 1, Draft' }).click();
  await expect(page.getByLabel('Ordinance date')).toHaveValue('2025-10-15');

  await page.getByRole('button', { name: 'Discard draft' }).click();
  const dialog = page.getByRole('dialog', { name: 'Discard this draft?' });
  await expect(dialog.getByRole('button', { name: 'Go back' })).toBeFocused();
  await dialog.getByRole('button', { name: 'Discard draft' }).click();
  await expect(page.getByText('The draft was discarded.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Start the annual budget' })).toBeVisible();
});

test('a posted budget is cancelled with a reason and started again', async ({ page, openApp }) => {
  await openApp({ ...READY, budgetItems: 3 });
  await logIn(page, TREASURER);
  await openBudget(page);
  await page.getByRole('button', { name: 'Open Ordinance No. 1, Posted' }).click();
  await page.getByRole('button', { name: 'Cancel this budget' }).click();
  const dialog = page.getByRole('dialog', { name: 'Cancel the annual budget for 2026?' });
  await expect(field(page, 'Reason')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(dialog.getByRole('alert')).toContainText('it is required');
  await field(page, 'Reason').fill('Wrong amount');
  await page.keyboard.press('Enter');
  await expect(
    page.getByRole('heading', { name: 'Annual budget for 2026: Cancelled' }),
  ).toBeFocused();
  await expect(page.getByText('Reason: Wrong amount')).toBeVisible();

  await page.getByRole('button', { name: 'Start again from this one' }).click();
  await expect(page.getByRole('heading', { name: 'Annual budget for 2026: draft' })).toBeFocused();
  await expect(field(page, 'Ordinance number')).toHaveValue('Ordinance No. 1');
  await expect(page.getByText('Total of the draft: ₱300.00')).toBeVisible();
  await post(page);
});

test('a failed post keeps the draft, and a lock keeps every added item', async ({
  page,
  openApp,
}) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await start(page);
  await fill(page);
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await failNext(page, 'post_budget', 'The disk is full. Nothing was changed.');
  const dialog = confirmDialog(page);
  await dialog.getByRole('button', { name: 'Post' }).click();
  await expect(dialog.getByRole('alert')).toContainText('The disk is full.');
  await dialog.getByRole('button', { name: 'Go back' }).click();

  await field(page, 'Ordinance number').fill('Ordinance No. 2');
  await expireSession(page);
  await page.getByRole('button', { name: 'Save ordinance' }).click();
  await field(page, 'Password').fill(TREASURER.password);
  await page.getByRole('button', { name: 'Unlock' }).click();
  await openBudget(page);
  await page.getByRole('button', { name: /^Open .*Draft$/ }).click();
  await expect(page.getByText('Total of the draft: ₱1,734.50')).toBeVisible();
});

test('the Administrator reads the budget and can change nothing', async ({ page, openApp }) => {
  await openApp({ ...READY, budgetItems: 3 });
  await logIn(page, ADMIN);
  await openBudget(page);
  await expect(page.getByRole('heading', { name: 'Budget for 2026: ₱300.00' })).toBeVisible();
  await page.getByRole('button', { name: 'Open Ordinance No. 1, Posted' }).click();
  await expect(page.getByRole('region', { name: 'Budget items' })).toContainText('₱100.00');
  await expect(
    page.getByRole('main').getByRole('button', { name: /Start|Cancel|Edit|Remove|Discard/ }),
  ).toHaveCount(0);
});

test('the page says what to set up first', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, TREASURER);
  await openBudget(page);
  await expect(page.getByText('Add a fiscal year first, on the Fiscal years page.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Start the annual budget' })).toHaveCount(0);
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  test(`the budget screens fit at ${size.width} x ${size.height}`, async ({ page, openApp }) => {
    await page.setViewportSize(size);
    await openApp({ ...READY, fiscalYears: [2026, 2027], budgetItems: 60, textSize: 'larger' });
    await logIn(page, TREASURER);
    await openBudget(page);
    await expect(page.getByRole('heading', { name: 'Budget for 2026: ₱6,000.00' })).toBeVisible();
    await expectFitsWidth(page);
    await page.getByRole('combobox', { name: 'Fiscal year' }).selectOption('2027');
    await page.getByRole('button', { name: 'Start the annual budget' }).click();
    await add(page, OPERATING, '5-02-030 Office Supplies Expenses', '99,999,999.99');
    await expect(page.getByText('The item was added.')).toBeVisible();
    await expectFitsWidth(page);
    await expectNoWindowScroll(page);
  });
}
