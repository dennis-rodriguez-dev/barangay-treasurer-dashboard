import { ADMIN, TREASURER, calls, expect, expectFitsWidth, field, logIn, test } from './fixtures';
import type { Page } from '@playwright/test';

// Funds (M1-11, decision 0013). Percentages and the "used" rule come from Rust; the stand-in
// mimics them. The rules are tested in Rust (crates/storage/tests/funds.rs).

async function openFunds(page: Page) {
  await page
    .getByRole('navigation', { name: 'Main menu' })
    .getByRole('link', { name: 'Funds' })
    .click();
  await expect(page.getByRole('heading', { name: 'Funds', level: 1 })).toBeVisible();
}

test('the Treasurer loads the standard funds by keyboard and sees their bases', async ({
  page,
  openApp,
}) => {
  await openApp();
  await logIn(page, TREASURER);
  await openFunds(page);
  await expect(page.getByText('No funds yet.')).toBeVisible();
  await expect(page.getByText('not bank accounts')).toBeVisible();

  const load = page.getByRole('button', { name: 'Load standard funds' });
  await load.focus();
  await page.keyboard.press('Enter');
  await expect(page.getByText('7 standard fund(s) were added')).toBeVisible();
  await expect(load).toHaveCount(0);

  const table = page.getByRole('table');
  await expect(table.locator('tbody tr')).toHaveCount(7);
  const df = table.getByRole('row', { name: /20% Development Fund/ });
  await expect(df).toContainText('20.00%');
  await expect(df).toContainText('Annual NTA');
  await expect(table.getByRole('row', { name: /Senior Citizens/ })).toContainText('0.00%');
  expect(await calls(page)).toEqual(expect.arrayContaining(['list_funds', 'load_fund_template']));
});

test('a fund is added, edited and deactivated by keyboard', async ({ page, openApp }) => {
  await openApp({ fundTemplateLoaded: true });
  await logIn(page, TREASURER);
  await openFunds(page);

  await page.getByRole('button', { name: 'Add fund' }).focus();
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Add fund' });
  await expect(field(page, 'Code')).toBeFocused();
  await field(page, 'Code').fill('tf');
  await field(page, 'Name').fill('Trust Fund');
  await field(page, 'Set-aside percentage').fill('12.5');
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  await expect(page.getByText('Fund TF was added.')).toBeVisible();
  await expect(page.getByRole('row', { name: /Trust Fund/ })).toContainText('12.50%');

  await page.getByRole('button', { name: 'Edit DF' }).click();
  const edit = page.getByRole('dialog', { name: 'Edit fund DF' });
  await expect(edit).toContainText('Base: Annual NTA');
  await expect(edit).toContainText('not enforced');
  await field(page, 'Set-aside percentage').fill('5');
  await field(page, 'Set-aside percentage').press('Enter');
  await expect(edit).toBeHidden();
  // Below the manual's minimum is accepted: nothing is enforced.
  await expect(page.getByRole('row', { name: /20% Development Fund/ })).toContainText('5.00%');

  await page.getByRole('button', { name: 'Deactivate TF' }).click();
  await expect(page.getByRole('row', { name: /Trust Fund/ })).toContainText('Inactive');
  await expect(page.getByRole('button', { name: 'Reactivate TF' })).toBeVisible();
  // There is no delete.
  await expect(page.getByRole('button', { name: /Delete/ })).toHaveCount(0);
});

test('an invalid percentage or a duplicate code keeps the dialog open', async ({
  page,
  openApp,
}) => {
  await openApp({ fundTemplateLoaded: true });
  await logIn(page, TREASURER);
  await openFunds(page);
  await page.getByRole('button', { name: 'Add fund' }).click();
  const dialog = page.getByRole('dialog', { name: 'Add fund' });
  await field(page, 'Code').fill('GF');
  await field(page, 'Name').fill('Another');
  await field(page, 'Set-aside percentage').fill('100.5');
  await field(page, 'Set-aside percentage').press('Enter');
  await expect(dialog).toContainText('The set-aside percentage is not valid');
  await field(page, 'Set-aside percentage').fill('10');
  await field(page, 'Set-aside percentage').press('Enter');
  await expect(dialog).toContainText('The fund code GF is already used. Nothing was changed.');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
});

test('a used fund shows its code as fixed', async ({ page, openApp }) => {
  await openApp({ fundTemplateLoaded: true, usedFunds: ['GF'] });
  await logIn(page, TREASURER);
  await openFunds(page);
  await page.getByRole('button', { name: 'Edit GF' }).click();
  await expect(field(page, 'Code')).toHaveCount(0);
  await expect(page.getByRole('dialog')).toContainText('Code: GF');
  await expect(page.getByRole('dialog')).toContainText('its code cannot change');
  await expect(field(page, 'Name')).toBeFocused();
});

test('the Administrator does not have Funds', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await expect(
    page.getByRole('navigation', { name: 'Main menu' }).getByRole('link', { name: 'Funds' }),
  ).toHaveCount(0);
  await page.evaluate(() => (window.location.hash = '#/funds'));
  await expect(page.getByRole('heading', { name: "This page isn't available" })).toBeVisible();
  expect(await calls(page)).not.toContain('list_funds');
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  test(`Funds fits ${size.width} x ${size.height} with larger text`, async ({ page, openApp }) => {
    await page.setViewportSize(size);
    await openApp({ fundTemplateLoaded: true, textSize: 'larger' });
    await logIn(page, TREASURER);
    await openFunds(page);
    await expect(page.locator('html')).toHaveClass(/text-larger/);
    await expectFitsWidth(page);
    await page.getByRole('button', { name: 'Edit DF' }).click();
    await expect(page.getByRole('button', { name: 'Save fund' })).toBeInViewport();
    await expectFitsWidth(page);
  });
}
