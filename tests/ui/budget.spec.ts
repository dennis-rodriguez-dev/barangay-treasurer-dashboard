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
  pagesOf,
  test,
} from './fixtures';
import type { Page } from '@playwright/test';

// The Budget page (M5-02 to M5-06, decision 0020). The amounts and rules come from Rust; the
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

test('a confirmation reopened at once stays open', async ({ page, openApp }) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await start(page);
  await fill(page);
  await page.getByRole('button', { name: 'Check and continue' }).press('Enter');
  await expect(confirmDialog(page)).toBeVisible();
  // The window reports a closed dialog a moment later. Reopen it before that report arrives.
  const reopened = await page.evaluate(async () => {
    const dialog = document.querySelector<HTMLDialogElement>('dialog[open]')!;
    const button = (name: string) =>
      [...document.querySelectorAll('button')].find((b) => b.textContent?.trim() === name)!;
    let reported = false;
    dialog.addEventListener('close', () => (reported = true), { once: true });
    button('Go back').click();
    await Promise.resolve();
    button('Check and continue').click();
    for (let step = 0; step < 100 && !dialog.open; step += 1) await Promise.resolve();
    const before = dialog.open && !reported;
    await new Promise((done) => setTimeout(done, 100));
    return { before, reported };
  });
  expect(reopened).toEqual({ before: true, reported: true });
  await expect(confirmDialog(page)).toBeVisible();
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
    page.getByRole('main').getByRole('button', { name: /Start|Cancel|Edit|Remove|Discard|Mark/ }),
  ).toHaveCount(0);
  await page.getByRole('button', { name: 'Back to the budget' }).click();
  await supplementalTab(page).click();
  await expect(page.getByText('No supplemental budgets for this year.')).toBeVisible();
  await expect(page.getByRole('tabpanel').getByRole('button', { name: /Start|Mark/ })).toHaveCount(
    0,
  );
});

const supplementalTab = (page: Page) => page.getByRole('tab', { name: 'Supplemental' });

/** Starts a supplemental draft that is paid from savings, dated 1 June. */
async function startSupplemental(page: Page) {
  await supplementalTab(page).click();
  await page.getByRole('button', { name: 'Start a supplemental budget' }).press('Enter');
  await expect(
    page.getByRole('heading', { name: 'Supplemental budget for 2026: draft' }),
  ).toBeFocused();
  await field(page, 'Ordinance number').fill('Ordinance No. 7');
  await page.getByLabel('Ordinance date').fill('2026-06-01');
  await page.getByRole('combobox', { name: 'Money from' }).selectOption({ label: 'Savings' });
}

const change = (page: Page) => page.getByRole('combobox', { name: 'Change' });

test('the Treasurer moves savings by keyboard and the total budget stays the same', async ({
  page,
  openApp,
}) => {
  await openApp({ ...READY, budgetItems: 3 });
  await logIn(page, TREASURER);
  await openBudget(page);
  await page.getByRole('tab', { name: 'Budget', exact: true }).press('ArrowRight');
  await expect(page.getByRole('heading', { name: 'Supplemental budgets for 2026' })).toBeVisible();
  await startSupplemental(page);

  // An item keeps its class, and the page says what it has now.
  await account(page).selectOption({ label: '5-09-100 Synthetic Expense 1' });
  await expect(page.getByText('This item has ₱100.00 in the posted budget.')).toBeVisible();
  await expect(page.getByRole('combobox', { name: 'Class' })).toHaveValue('2');
  await change(page).selectOption({ label: 'Take out' });
  await field(page, 'Amount').fill('40');
  await field(page, 'Amount').press('Enter');
  await expect(page.getByText('The item was added.')).toBeVisible();
  await expect(change(page)).toHaveValue('1');
  await page.getByRole('button', { name: 'Check and continue' }).press('Enter');
  await expect(page.getByRole('alert')).toContainText('₱0.00 is added and ₱40.00 is taken out');
  await account(page).selectOption({ label: '5-04-020 Machinery and Equipment' });
  await expect(page.getByText('This item is not in the posted budget yet.')).toBeVisible();
  await add(page, 'Capital Outlay', '5-04-020 Machinery and Equipment', '40');
  await expect(page.getByText('Change in the total budget: ₱0.00')).toBeVisible();

  await page.getByRole('button', { name: 'Edit 5-09-100 Synthetic Expense 1, GF' }).click();
  await expect(change(page)).toHaveValue('2');
  await expect(field(page, 'Amount')).toHaveValue('40.00');
  await page.getByRole('button', { name: 'Clear' }).click();

  await page.getByRole('button', { name: 'Check and continue' }).press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Post the supplemental budget for 2026?' });
  for (const text of ['Ordinance No. 7', 'Savings', 'Change in the total budget']) {
    await expect(dialog).toContainText(text);
  }
  await expect(dialog.getByRole('button', { name: 'Go back' })).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect(
    page.getByRole('heading', { name: 'Supplemental budget for 2026: Posted' }),
  ).toBeFocused();

  await page.getByRole('button', { name: 'Back to the budget' }).press('Enter');
  await expect(page.getByRole('heading', { name: 'Supplemental budgets for 2026' })).toBeFocused();
  await supplementalTab(page).press('ArrowLeft');
  await expect(page.getByRole('heading', { name: 'Budget for 2026: ₱300.00' })).toBeVisible();
  const items = page.getByRole('region', { name: 'Posted budget items' });
  await expect(items.getByRole('row', { name: /Synthetic Expense 1/ })).toContainText('₱60.00');
  await expect(items.getByRole('row', { name: /Machinery/ })).toContainText('₱40.00');
});

test('a supplemental budget is cancelled with a reason and gives the amounts back', async ({
  page,
  openApp,
}) => {
  await openApp({ ...READY, budgetItems: 3 });
  await logIn(page, TREASURER);
  await openBudget(page);
  await startSupplemental(page);
  await page.getByRole('combobox', { name: 'Money from' }).selectOption({ label: 'New revenue' });
  await add(page, OPERATING, '5-02-030 Office Supplies Expenses', '25.50');
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Post' }).click();
  await expect(page.getByText('The supplemental budget was posted.')).toBeVisible();
  await page.getByRole('button', { name: 'Back to the budget' }).click();
  await page.getByRole('button', { name: 'Open Ordinance No. 7, Posted' }).click();
  await page.getByRole('button', { name: 'Cancel this budget' }).click();
  await field(page, 'Reason').fill('Wrong ordinance');
  await page.keyboard.press('Enter');
  await expect(
    page.getByRole('heading', { name: 'Supplemental budget for 2026: Cancelled' }),
  ).toBeFocused();
  // A copy started right away shows what the item has now, without the cancelled change.
  await page.getByRole('button', { name: 'Start again from this one' }).click();
  await account(page).selectOption({ label: '5-02-030 Office Supplies Expenses' });
  await expect(page.getByText('This item is not in the posted budget yet.')).toBeVisible();
  await page.getByRole('button', { name: 'Clear' }).click();
  await page.getByRole('button', { name: 'Back to the budget' }).click();
  const rows = page.getByRole('row', { name: /Ordinance No. 7/ });
  await expect(rows.filter({ hasText: 'Cancelled' })).toContainText('₱25.50');
  await expect(rows.filter({ hasText: 'Draft' })).toContainText('₱25.50');
  await page.getByRole('tab', { name: 'Budget', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Budget for 2026: ₱300.00' })).toBeVisible();
});

test('a marked item continues into the next year, outside its total', async ({ page, openApp }) => {
  await openApp({ ...READY, fiscalYears: [2026, 2027], budgetItems: 3 });
  await logIn(page, TREASURER);
  await openBudget(page);
  const row = page.getByRole('row', { name: /Synthetic Expense 2/ });
  await expect(row).toContainText('No');
  await row.getByRole('button', { name: 'Mark continuing' }).press('Enter');
  await expect(page.getByText('What is left at year end carries over.')).toBeVisible();
  await expect(row).toContainText('Yes');
  // The focus stays on the row's button.
  await expect(row.getByRole('button', { name: 'Remove mark' })).toBeFocused();

  const year = page.getByRole('combobox', { name: 'Fiscal year' });
  await year.selectOption('2027');
  await expect(page.getByRole('heading', { name: 'Budget for 2027: ₱0.00' })).toBeVisible();
  const carried = page.getByRole('region', { name: 'Continuing from earlier years: ₱100.00' });
  await expect(carried.getByRole('row', { name: /Synthetic Expense 2/ })).toContainText('2026');
  await expect(page.getByText('not part of the 2027 budget total')).toBeVisible();
  await supplementalTab(page).click();
  await expect(page.getByText('Post the annual budget of 2027 first.')).toBeVisible();

  await year.selectOption('2026');
  await page.getByRole('tab', { name: 'Budget', exact: true }).click();
  await row.getByRole('button', { name: 'Remove mark' }).click();
  await expect(page.getByText('What is left at year end lapses.')).toBeVisible();
  await year.selectOption('2027');
  await expect(page.getByRole('heading', { name: 'Budget for 2027: ₱0.00' })).toBeVisible();
  await expect(carried).toHaveCount(0);
});

const printout = (page: Page) => page.locator('.printout');
const statement = (page: Page) => page.getByRole('region', { name: /^Statement as of/ });
const upTo = (page: Page) => page.getByRole('combobox', { name: 'Up to the end of' });
const NO_OBLIGATIONS =
  'Obligations are ₱0.00 because this version does not record disbursement vouchers yet.';

async function openSaob(page: Page) {
  await page.getByRole('tab', { name: 'SAOB' }).click();
  await expect(statement(page)).toBeVisible();
}

/** The amounts of one row of the statement, in the order of its columns. */
async function expectRow(page: Page, name: string, amounts: string[]) {
  const row = statement(page)
    .getByRole('row')
    .filter({ has: page.getByRole('rowheader', { name, exact: true }) });
  await expect(row.getByRole('cell')).toHaveText(amounts);
}

test('the statement follows the ordinances month by month and carries marked items', async ({
  page,
  openApp,
}) => {
  await openApp({ ...READY, fiscalYears: [2026, 2027], budgetItems: 2 });
  await logIn(page, TREASURER);
  await openBudget(page);
  await page.getByRole('button', { name: 'Mark continuing' }).first().click();
  await expect(page.getByText('What is left at year end carries over.')).toBeVisible();
  await startSupplemental(page);
  await account(page).selectOption({ label: '5-09-100 Synthetic Expense 1' });
  await change(page).selectOption({ label: 'Take out' });
  await field(page, 'Amount').fill('30');
  await field(page, 'Amount').press('Enter');
  await expect(change(page)).toHaveValue('1');
  await add(page, 'Capital Outlay', '5-04-020 Machinery and Equipment', '30');
  await expect(page.getByText('Change in the total budget: ₱0.00')).toBeVisible();
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Post' }).click();
  await page.getByRole('button', { name: 'Back to the budget' }).click();

  // The tabs and the month work by keyboard.
  await supplementalTab(page).press('ArrowRight');
  await expect(statement(page)).toContainText('Statement as of 31 December 2026');
  await expect(page.getByText(NO_OBLIGATIONS).first()).toBeVisible();
  await expect(page.getByText('Provisional layout').first()).toBeVisible();
  await expect(page.getByText('December 2026 has not ended yet').first()).toBeVisible();
  const zero = '₱0.00';
  await expectRow(page, '5-09-100 Synthetic Expense 1 (GF)', [
    '₱100.00',
    '-₱30.00',
    '₱70.00',
    zero,
    '₱70.00',
  ]);
  await expectRow(page, `Subtotal, ${OPERATING}`, [
    '₱200.00',
    '-₱30.00',
    '₱170.00',
    zero,
    '₱170.00',
  ]);
  await expectRow(page, 'Subtotal, Capital Outlay', [zero, '₱30.00', '₱30.00', zero, '₱30.00']);
  await expectRow(page, 'Total, current year', ['₱200.00', zero, '₱200.00', zero, '₱200.00']);
  await expect(statement(page).getByText('Total, current year and continuing')).toHaveCount(0);

  // The ordinance is dated 1 June, so May does not have it.
  await upTo(page).selectOption({ label: 'May' });
  await expect(statement(page)).toContainText('Statement as of 31 May 2026');
  await expect(page.getByText('has not ended yet')).toHaveCount(0);
  await expect(statement(page).getByText('Machinery and Equipment')).toHaveCount(0);

  await page.getByRole('combobox', { name: 'Fiscal year' }).selectOption('2027');
  await expect(statement(page)).toContainText('Statement as of 31 January 2027');
  await expect(upTo(page)).toHaveValue('1');
  await expect(statement(page)).toContainText('No budget is posted for 2027.');
  await expectRow(page, '5-09-100 Synthetic Expense 1 (GF), 2026', [
    '₱100.00',
    '-₱30.00',
    '₱70.00',
    zero,
    '₱70.00',
  ]);
  const all = ['₱100.00', '-₱30.00', '₱70.00', zero, '₱70.00'];
  await expectRow(page, 'Total, current year and continuing', all);
});

test('the Administrator reads and prints the statement alone on one A4 page', async ({
  page,
  openApp,
}) => {
  await openApp({
    ...READY,
    budgetItems: 5,
    barangayName: 'Barangay Synthetic',
    punongBarangayName: 'Pia Punong',
    textSize: 'larger',
  });
  await page.evaluate(() => {
    window.print = () => document.body.setAttribute('data-printed', 'yes');
  });
  await logIn(page, ADMIN);
  await openBudget(page);
  await openSaob(page);
  // Nothing can be changed here.
  await expect(page.getByRole('tabpanel').getByRole('button')).toHaveText(['Print']);
  await expect(page.getByRole('tabpanel').getByRole('textbox')).toHaveCount(0);
  await expect(printout(page)).toBeHidden();
  const before = (await calls(page)).length;
  await page.getByRole('button', { name: 'Print' }).press('Enter');
  await expect(page.locator('body')).toHaveAttribute('data-printed', 'yes');
  // It was read again just before printing, so the figures and the date are current.
  expect((await calls(page)).slice(before)).toContain('get_saob');

  await page.emulateMedia({ media: 'print' });
  await expect(printout(page)).toBeVisible();
  for (const text of [
    'Barangay Synthetic',
    'Statement of Appropriations, Obligations and Balances',
    'Fiscal year 2026, as of 31 December 2026',
    'Printed on Friday, 18 December 2026.',
    NO_OBLIGATIONS,
    'Provisional layout, not yet checked against the official COA form.',
    'Chairperson, Committee on Appropriations',
    'Pia Punong',
  ]) {
    await expect(printout(page)).toContainText(text);
  }
  const total = printout(page).getByRole('row', { name: /^Total, current year/ });
  await expect(total.getByRole('cell')).toHaveText([
    '₱500.00',
    '₱0.00',
    '₱500.00',
    '₱0.00',
    '₱500.00',
  ]);
  await expect(page.getByRole('navigation')).toHaveCount(0);
  await expect(page.getByRole('tab')).toHaveCount(0);
  await expect(page.getByRole('button')).toHaveCount(0);
  const pdf = await page.pdf({
    preferCSSPageSize: true,
    ...(process.env.BTD_SHOTS ? { path: `${process.env.BTD_SHOTS}/saob-short.pdf` } : {}),
  });
  expect(pagesOf(pdf)).toEqual({ count: 1, a4: true });
});

test('a long statement flows over several pages with every item', async ({ page, openApp }) => {
  await openApp({ ...READY, budgetItems: 150 });
  await logIn(page, ADMIN);
  await openBudget(page);
  await openSaob(page);
  await page.emulateMedia({ media: 'print' });
  // The width of A4 between the margins, at 96 pixels an inch.
  await page.setViewportSize({ width: 703, height: 1000 });
  await expectFitsWidth(page);
  await expect(printout(page).getByRole('row', { name: /Synthetic Expense/ })).toHaveCount(150);
  const pdf = await page.pdf({
    preferCSSPageSize: true,
    ...(process.env.BTD_SHOTS ? { path: `${process.env.BTD_SHOTS}/saob-long.pdf` } : {}),
  });
  const pages = pagesOf(pdf);
  expect(pages.a4).toBe(true);
  // 150 items on one or two lines each; more pages would mean wasted or blank ones.
  expect(pages.count).toBeGreaterThan(2);
  expect(pages.count).toBeLessThan(9);
});

test('an amount of ₱100 million prints on one line', async ({ page, openApp }) => {
  await openApp({ ...READY, budgetItems: 1 });
  await logIn(page, TREASURER);
  await openBudget(page);
  await startSupplemental(page);
  await page.getByRole('combobox', { name: 'Money from' }).selectOption({ label: 'New revenue' });
  await add(page, OPERATING, '5-02-030 Office Supplies Expenses', '99,999,999.99');
  await expect(page.getByText('The item was added.')).toBeVisible();
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Post' }).click();
  await page.getByRole('button', { name: 'Back to the budget' }).click();
  await openSaob(page);
  await page.emulateMedia({ media: 'print' });
  await page.setViewportSize({ width: 703, height: 1000 });
  await expect(printout(page)).toContainText('₱100,000,099.99');
  const broken = await printout(page).evaluate((paper) =>
    [...paper.querySelectorAll('td')]
      .filter((cell) => {
        const text = document.createRange();
        text.selectNodeContents(cell);
        return new Set([...text.getClientRects()].map(({ top }) => top)).size > 1;
      })
      .map((cell) => cell.textContent),
  );
  expect(broken).toEqual([]);
});

test('a failed statement shows no old figures', async ({ page, openApp }) => {
  await openApp({ ...READY, budgetItems: 2 });
  await logIn(page, TREASURER);
  await openBudget(page);
  await openSaob(page);
  await failNext(page, 'get_saob', 'The statement could not be read.');
  await upTo(page).selectOption({ label: 'March' });
  await expect(page.getByRole('alert')).toHaveText('The statement could not be read.');
  await expect(statement(page)).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Print' })).toHaveCount(0);
  await upTo(page).selectOption({ label: 'April' });
  await expect(statement(page)).toContainText('Statement as of 30 April 2026');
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
    await startSupplemental(page);
    await account(page).selectOption({ label: '5-09-100 Synthetic Expense 1' });
    await change(page).selectOption({ label: 'Take out' });
    await field(page, 'Amount').fill('99,999,999.99');
    await field(page, 'Amount').press('Enter');
    await expect(page.getByText('The item was added.')).toBeVisible();
    await expectFitsWidth(page);
    await page.getByRole('button', { name: 'Back to the budget' }).click();
    await expect(page.getByRole('region', { name: 'Supplemental budgets' })).toBeVisible();
    await expectFitsWidth(page);
    await page.getByRole('tab', { name: 'Budget', exact: true }).click();
    await page.getByRole('button', { name: 'Mark continuing' }).first().click();
    await page.getByRole('combobox', { name: 'Fiscal year' }).selectOption('2027');
    await page.getByRole('button', { name: 'Start the annual budget' }).click();
    await add(page, OPERATING, '5-02-030 Office Supplies Expenses', '99,999,999.99');
    await expect(page.getByText('The item was added.')).toBeVisible();
    await expectFitsWidth(page);
    await expectNoWindowScroll(page);
    await field(page, 'Ordinance number').fill('Ordinance No. 8');
    await page.getByLabel('Ordinance date').fill('2026-12-01');
    await page.getByRole('button', { name: 'Check and continue' }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Post' }).click();
    await page.getByRole('button', { name: 'Back to the budget' }).click();
    await openSaob(page);
    await expect(statement(page)).toContainText('₱100,000,099.99');
    await expectFitsWidth(page);
    await expectNoWindowScroll(page);
  });
}
