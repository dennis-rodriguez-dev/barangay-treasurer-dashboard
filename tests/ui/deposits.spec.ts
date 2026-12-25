import {
  ADMIN,
  TREASURER,
  calls,
  expect,
  expectFitsWidth,
  expectNoWindowScroll,
  expireSession,
  field,
  logIn,
  test,
  type MockConfig,
} from './fixtures';
import type { Page } from '@playwright/test';

// The Deposits page and the RCD's deposits part (M3-01 to M3-04, decision 0017). The amounts and
// rules come from Rust; the stand-in mimics them. The rules are tested in Rust
// (crates/storage/tests/deposits.rs and deposits_commands.rs).

/** One RCD of ₱50.00 in checks and ₱300.00 in cash, and ₱1,000.00 on hand at the start. */
const READY: MockConfig = {
  collectionsReady: true,
  receipts: 7,
  rcdPosted: true,
  depositsReady: true,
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

const confirmDialog = (page: Page) => page.getByRole('dialog', { name: 'Post this deposit?' });

/** Records a deposit of what `names` tick, up to the summary. */
async function prepare(page: Page, names: string[]) {
  await page.getByRole('button', { name: 'Record a deposit' }).click();
  for (const name of names) await page.getByRole('checkbox', { name }).check();
  await field(page, 'Deposit slip reference').fill('DS-1');
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await expect(confirmDialog(page)).toBeVisible();
}

async function post(page: Page, names: string[]) {
  await prepare(page, names);
  await confirmDialog(page).getByRole('button', { name: 'Post' }).click();
  await expect(confirmDialog(page)).toBeHidden();
}

test('a new Treasurer adds a bank account and the opening balances by keyboard', async ({
  page,
  openApp,
}) => {
  await openApp({ collectionsReady: true });
  await logIn(page, TREASURER);
  await openPage(page, 'Deposits');
  await expect(page.getByText('Add a bank account first')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Record a deposit' })).toHaveCount(0);

  await page.getByRole('tab', { name: 'Deposits' }).focus();
  await page.keyboard.press('End');
  await page.getByRole('button', { name: 'Add bank account' }).press('Enter');
  await expect(field(page, 'Bank')).toBeFocused();
  await page.keyboard.press('Enter');
  const form = page.getByRole('dialog', { name: 'Add bank account' });
  await expect(form.getByRole('alert')).toContainText('The bank is not valid');
  await field(page, 'Bank').fill('Synthetic Bank');
  await field(page, 'Account number').fill('00-1234-5');
  await field(page, 'Account name').fill('Barangay Synthetic');
  await field(page, 'Account name').press('Enter');
  await expect(form).toBeHidden();
  await expect(page.getByRole('row', { name: /00-1234-5/ })).toContainText('Active');

  await page.getByRole('tab', { name: 'Bank accounts' }).press('ArrowLeft');
  await page.getByLabel('Start month').selectOption({ label: 'December 2026' });
  await page.getByRole('button', { name: 'Add money on hand' }).press('Enter');
  const line = page.getByRole('group', { name: 'Money on hand, line 1' });
  await line.getByLabel('Description').fill('Old collections');
  await line.getByLabel('Kind').selectOption({ label: 'Checks' });
  await line.getByLabel('Amount').fill('1,000.50');
  await field(page, 'Synthetic Bank 00-1234-5').fill('50,000');
  await field(page, 'Synthetic Bank 00-1234-5').press('Enter');
  const confirm = page.getByRole('dialog', { name: 'Save the opening balances?' });
  for (const text of ['December 2026', '₱0.00', '₱1,000.50', '₱50,000.00']) {
    await expect(confirm).toContainText(text);
  }
  await expect(confirm).not.toContainText("can't be edited or deleted");
  // Enter by habit saves nothing.
  await expect(confirm.getByRole('button', { name: 'Go back' })).toBeFocused();
  expect(await calls(page)).not.toContain('save_opening_balances');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect(page.getByText('The opening balances were saved.')).toBeVisible();
  // They can still be corrected.
  await expect(line.getByLabel('Amount')).toHaveValue('1,000.50');

  await page.getByRole('tab', { name: 'Opening balances' }).press('Home');
  await expect(page.getByRole('region', { name: 'Not yet deposited' })).toContainText('₱1,000.50');
  await expect(page.getByRole('button', { name: 'Record a deposit' })).toBeVisible();
});

test('a used bank account keeps its bank and number', async ({ page, openApp }) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openPage(page, 'Deposits');
  await page.getByRole('tab', { name: 'Bank accounts' }).click();
  await page.getByRole('button', { name: 'Edit 00-1234-5' }).click();
  await expect(page.getByText('This account is used')).toBeVisible();
  await expect(field(page, 'Account number')).toHaveCount(0);
  await expect(field(page, 'Account name')).toBeFocused();
  await page.keyboard.press('Escape');

  await page.getByRole('button', { name: 'Deactivate 00-1234-5' }).click();
  await expect(page.getByRole('row', { name: /00-1234-5/ })).toContainText('Inactive');
  await expect(page.getByRole('button', { name: /Delete/ })).toHaveCount(0);
  await page.getByRole('tab', { name: 'Deposits' }).click();
  await expect(page.getByText('Add a bank account first')).toBeVisible();
});

test('the Treasurer posts a deposit by keyboard, for what was ticked', async ({
  page,
  openApp,
}) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openPage(page, 'Deposits');
  await page.getByRole('button', { name: 'Record a deposit' }).press('Enter');
  await expect(page.getByRole('heading', { name: 'Record a deposit' })).toBeFocused();
  await expect(page.getByLabel('Date on the slip')).toHaveValue('2026-12-18');
  // The only bank account is already chosen.
  await expect(page.getByRole('combobox', { name: 'Bank account' })).toHaveValue('1');

  await field(page, 'Deposit slip reference').fill('DS-1');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toContainText('tick at least one');
  await page.getByRole('checkbox', { name: 'Old collections, Cash' }).press('Space');
  await page.getByRole('checkbox', { name: 'RCD 2026-12-0001, Cash' }).press('Space');
  await page.keyboard.press('Enter');

  const dialog = confirmDialog(page);
  await expect(dialog).toContainText('Synthetic Bank 00-1234-5');
  await expect(dialog).toContainText('RCD 2026-12-0001, cash: ₱300.00');
  await expect(dialog).toContainText('₱1,300.00');
  // Enter by habit posts nothing.
  await expect(dialog.getByRole('button', { name: 'Go back' })).toBeFocused();
  expect(await calls(page)).not.toContain('post_deposit');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect(page.getByText('The deposit of ₱1,300.00 was posted.')).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Deposit DS-1: Posted' })).toBeFocused();
  await expect(page.getByRole('button', { name: /Edit|Delete/ })).toHaveCount(0);

  await page.getByRole('button', { name: 'Back to the list' }).click();
  // The checks of the same RCD are still waiting; the cash is not.
  const waiting = page.getByRole('region', { name: 'Not yet deposited' });
  await expect(waiting.getByRole('row')).toHaveCount(2);
  await expect(waiting).toContainText('₱50.00');
  // The money on hand was used, so the opening balances are fixed.
  await page.getByRole('tab', { name: 'Opening balances' }).click();
  await expect(page.getByText("These can't be changed now")).toBeVisible();
  await expect(page.getByRole('region', { name: 'Bank balances' })).toContainText('₱50,000.00');
  await expect(page.getByRole('button', { name: 'Check and continue' })).toHaveCount(0);
});

test('a refused deposit says why and keeps what was typed', async ({ page, openApp }) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openPage(page, 'Deposits');
  await page.getByRole('button', { name: 'Record a deposit' }).click();
  await page.getByLabel('Date on the slip').fill('2026-12-10');
  await field(page, 'Deposit slip reference').fill('DS-9');
  await page.getByRole('checkbox', { name: 'RCD 2026-12-0001, Checks' }).check();
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await expect(page.getByRole('alert')).toContainText('after the deposit date');
  await expect(field(page, 'Deposit slip reference')).toHaveValue('DS-9');
  await expect(page.getByRole('checkbox', { name: 'RCD 2026-12-0001, Checks' })).toBeChecked();
});

test('a deposited RCD is locked and shows its deposit until it is cancelled', async ({
  page,
  openApp,
}) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openPage(page, 'Collections');
  await page.getByRole('tab', { name: 'RCD' }).click();
  await page.getByRole('button', { name: 'Open 2026-12-0001' }).click();
  await expect(page.getByText('Not deposited yet.')).toBeVisible();
  /** Everything on paper except part B. */
  const original = () =>
    page
      .locator('.printout')
      .evaluate((paper) =>
        [...paper.children]
          .filter((part) => !part.querySelector('.deposits'))
          .map((part) => part.textContent),
      );
  const asPosted = await original();
  await expect(page.getByRole('button', { name: 'Cancel this RCD' })).toBeVisible();

  await openPage(page, 'Deposits');
  await post(page, ['RCD 2026-12-0001, Cash', 'Old collections, Cash']);
  await openPage(page, 'Collections');
  await page.getByRole('tab', { name: 'RCD' }).click();
  await page.getByRole('button', { name: 'Open 2026-12-0001' }).click();
  // Only the RCD's own share, not the whole deposit.
  const deposits = page.getByRole('region', { name: 'Deposits of this RCD' });
  await expect(deposits).toContainText('Synthetic Bank 00-1234-5');
  await expect(deposits).toContainText('₱300.00');
  await expect(page.getByText('cancel its deposit first')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Cancel this RCD' })).toHaveCount(0);

  await page.emulateMedia({ media: 'print' });
  const printed = page.locator('.printout .deposits');
  await expect(printed).toContainText('DS-1');
  await expect(printed).toContainText('₱300.00');
  // One deposit and two blank rows to write on.
  await expect(printed.locator('tbody tr')).toHaveCount(3);
  await expect(page.locator('.printout')).toContainText('Printed on December 18, 2026.');
  expect(await original()).toEqual(asPosted);
  await page.emulateMedia({ media: 'screen' });

  await openPage(page, 'Deposits');
  await page.getByRole('button', { name: 'Open DS-1' }).click();
  await page.getByRole('button', { name: 'Cancel this deposit' }).click();
  const dialog = page.getByRole('dialog', { name: 'Cancel deposit DS-1?' });
  await expect(field(page, 'Reason')).toBeFocused();
  await field(page, 'Reason').press('Enter');
  await expect(dialog.getByRole('alert')).toContainText('The reason is not valid');
  await field(page, 'Reason').fill('Wrong account');
  await field(page, 'Reason').press('Enter');
  await expect(dialog).toBeHidden();
  await expect(page.getByText('Its collections are undeposited.')).toBeVisible();
  await expect(
    page.getByRole('region', { name: 'Not yet deposited' }).getByRole('row'),
  ).toHaveCount(4);

  // The cancelled deposit stays readable.
  await page.getByRole('button', { name: 'Open DS-1' }).click();
  await expect(page.getByText('Reason: Wrong account')).toBeVisible();
  await expect(page.getByRole('region', { name: 'What it covers' })).toContainText('₱300.00');
  await expect(page.getByRole('button', { name: 'Cancel this deposit' })).toHaveCount(0);
});

test('an ended session posts no deposit', async ({ page, openApp }) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openPage(page, 'Deposits');
  await prepare(page, ['Old collections, Cash']);
  await expireSession(page);
  await confirmDialog(page).getByRole('button', { name: 'Post' }).click();
  await expect(page.getByRole('button', { name: 'Unlock' })).toBeVisible();
});

test('a read-only session shows why nothing was saved', async ({ page, openApp }) => {
  await openApp({ ...READY, auditBroken: true });
  await logIn(page, TREASURER);
  await openPage(page, 'Deposits');
  await prepare(page, ['Old collections, Cash']);
  await confirmDialog(page).getByRole('button', { name: 'Post' }).click();
  await expect(confirmDialog(page).getByRole('alert')).toContainText('The change was not saved');
});

test('the Administrator cannot reach the Deposits page', async ({ page, openApp }) => {
  await openApp(READY);
  await logIn(page, ADMIN);
  await expect(page.getByRole('link', { name: 'Deposits' })).toHaveCount(0);
  await page.evaluate(() => (window.location.hash = '#/deposits'));
  await expect(page.getByRole('heading', { name: "This page isn't available" })).toBeVisible();
  await expect(page.getByRole('tab')).toHaveCount(0);
  expect((await calls(page)).filter((name) => /deposit|bank|opening/.test(name))).toEqual([]);
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  test(`the Deposits page fits ${size.width} x ${size.height} with larger text`, async ({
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
    await openApp({ ...READY, textSize: 'larger' });
    await logIn(page, TREASURER);
    await openPage(page, 'Deposits');
    await expect(page.getByRole('button', { name: 'Record a deposit' })).toBeInViewport();
    await fits('deposits-list');
    await page.getByRole('tab', { name: 'Bank accounts' }).click();
    await expect(page.getByRole('row', { name: /00-1234-5/ })).toBeVisible();
    await fits('deposits-accounts');
    await page.getByRole('tab', { name: 'Opening balances' }).click();
    await expect(page.getByLabel('Start month')).toBeVisible();
    await fits('deposits-opening');
    await page.getByRole('tab', { name: 'Deposits' }).click();
    await prepare(page, ['Old collections, Cash', 'RCD 2026-12-0001, Cash']);
    await expect(
      confirmDialog(page).getByRole('button', { name: 'Post', exact: true }),
    ).toBeInViewport();
    await fits('deposits-confirm');
    await confirmDialog(page).getByRole('button', { name: 'Go back' }).click();
    await fits('deposits-form');
    await page.getByRole('button', { name: 'Check and continue' }).click();
    await confirmDialog(page).getByRole('button', { name: 'Post' }).click();
    await expect(page.getByRole('button', { name: 'Cancel this deposit' })).toBeInViewport();
    await fits('deposits-detail');
  });
}
