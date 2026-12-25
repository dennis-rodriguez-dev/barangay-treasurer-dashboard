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

// The RCD tab (M2-05, decision 0016). What an RCD takes, its totals and what blocks it come from
// Rust; the stand-in mimics them. The rules are tested in Rust (crates/storage/tests/rcds.rs).

const READY: MockConfig = {
  collectionsReady: true,
  receipts: 7,
  barangayName: 'Barangay Synthetic',
  treasurerName: 'Tess Treasurer',
};

async function openRcds(page: Page) {
  await page
    .getByRole('navigation', { name: 'Main menu' })
    .getByRole('link', { name: 'Collections' })
    .click();
  await page.getByRole('tab', { name: 'RCD' }).click();
  await expect(page.getByLabel('Report receipts up to')).toBeVisible();
}

const confirmDialog = (page: Page) => page.getByRole('dialog', { name: 'Post this RCD?' });

async function postUpTo(page: Page, date: string) {
  await page.getByLabel('Report receipts up to').fill(date);
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await page.getByRole('button', { name: 'Post this RCD' }).click();
  await confirmDialog(page).getByRole('button', { name: 'Post' }).click();
  await expect(confirmDialog(page)).toBeHidden();
}

test('the Treasurer checks and posts an RCD by keyboard', async ({ page, openApp }) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await page
    .getByRole('navigation', { name: 'Main menu' })
    .getByRole('link', { name: 'Collections' })
    .click();
  await page.getByRole('tab', { name: 'Receipts' }).focus();
  await page.keyboard.press('End');
  await expect(page.getByRole('tab', { name: 'RCD' })).toBeFocused();
  await expect(page.getByText('7 unreported receipts')).toBeVisible();
  // The latest date allowed is already offered.
  await expect(page.getByLabel('Report receipts up to')).toHaveValue('2026-12-18');
  await page.getByLabel('Report receipts up to').press('Enter');

  await expect(page.getByRole('heading', { name: 'Check the RCD before posting' })).toBeFocused();
  await expect(page.getByText('Total collections ₱350.00', { exact: true })).toBeVisible();
  await expect(page.getByRole('region', { name: 'By fund' })).toContainText('₱350.00');
  const booklet = page.getByRole('region', { name: 'Accountability for official receipts' });
  await expect(booklet).toContainText('7 (0000051 to 0000057)');
  await expect(booklet).toContainText('143 (0000058 to 0000200)');

  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  const dialog = confirmDialog(page);
  await expect(dialog).toContainText('₱350.00');
  await expect(dialog).toContainText('Tess Treasurer');
  // Enter by habit posts nothing.
  await expect(dialog.getByRole('button', { name: 'Go back' })).toBeFocused();
  expect(await calls(page)).not.toContain('post_rcd');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect(page.getByText('RCD 2026-12-0001 was posted.')).toBeVisible();
  await expect(page.getByRole('heading', { name: 'RCD 2026-12-0001: Posted' })).toBeFocused();

  await page.getByRole('button', { name: 'Back to the list' }).click();
  await expect(page.getByText('Every recorded receipt is already reported.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Check and continue' })).toHaveCount(0);
  await expect(page.getByRole('row', { name: /2026-12-0001/ })).toContainText('₱350.00');
});

test('what blocks an RCD is listed and it cannot be posted', async ({ page, openApp }) => {
  await openApp({ ...READY, treasurerName: '' });
  await logIn(page, TREASURER);
  await openRcds(page);
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await expect(page.getByRole('alert')).toContainText("The Treasurer's name is blank");
  await expect(page.getByRole('button', { name: 'Post this RCD' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Back to the list' }).click();

  // A refused date keeps the list and says why.
  await page.getByLabel('Report receipts up to').fill('2026-12-01');
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await expect(page.getByRole('alert')).toContainText('no unreported receipt is dated');
  await expect(page.getByLabel('Report receipts up to')).toHaveValue('2026-12-01');
});

test('only the newest RCD is cancelled, and its receipts are free again', async ({
  page,
  openApp,
}) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openRcds(page);
  await postUpTo(page, '2026-12-10');
  await page.getByRole('button', { name: 'Back to the list' }).click();
  await postUpTo(page, '2026-12-18');

  // A reported receipt says so and can't be changed.
  await page.getByRole('tab', { name: 'Receipts' }).click();
  await page.getByRole('button', { name: 'Details of 0000057' }).click();
  const receipt = page.getByRole('dialog', { name: 'Receipt 0000057: Posted' });
  await expect(receipt).toContainText('Reported in RCD 2026-12-0002');
  await expect(receipt.getByRole('button')).toHaveText(['Close']);
  await page.keyboard.press('Escape');

  await page.getByRole('tab', { name: 'RCD' }).click();
  await page.getByRole('button', { name: 'Open 2026-12-0001' }).click();
  await expect(page.getByRole('heading', { name: 'RCD 2026-12-0001: Posted' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Cancel this RCD' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Back to the list' }).click();

  await page.getByRole('button', { name: 'Open 2026-12-0002' }).click();
  await page.getByRole('button', { name: 'Cancel this RCD' }).click();
  const dialog = page.getByRole('dialog', { name: 'Cancel RCD 2026-12-0002?' });
  await expect(field(page, 'Reason')).toBeFocused();
  await field(page, 'Reason').press('Enter');
  await expect(dialog.getByRole('alert')).toContainText('The reason is not valid');
  await field(page, 'Reason').fill('Wrong date');
  await field(page, 'Reason').press('Enter');
  await expect(dialog).toBeHidden();
  await expect(page.getByText('Its receipts are unreported again.')).toBeVisible();
  await expect(page.getByText('2 unreported receipts')).toBeVisible();

  // The cancelled report stays readable, and nothing can be edited or deleted.
  await page.getByRole('button', { name: 'Open 2026-12-0002' }).click();
  await expect(page.getByText('Reason: Wrong date')).toBeVisible();
  await expect(page.getByRole('region', { name: 'Receipts reported' })).toContainText('0000057');
  await expect(page.getByRole('button', { name: /Edit|Delete|Cancel this/ })).toHaveCount(0);
});

test('an ended session posts no RCD', async ({ page, openApp }) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openRcds(page);
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await page.getByRole('button', { name: 'Post this RCD' }).click();
  await expireSession(page);
  await confirmDialog(page).getByRole('button', { name: 'Post' }).click();
  await expect(page.getByRole('button', { name: 'Unlock' })).toBeVisible();
});

test('a read-only session shows why the RCD was not posted', async ({ page, openApp }) => {
  await openApp({ ...READY, auditBroken: true });
  await logIn(page, TREASURER);
  await openRcds(page);
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await page.getByRole('button', { name: 'Post this RCD' }).click();
  await confirmDialog(page).getByRole('button', { name: 'Post' }).click();
  await expect(confirmDialog(page).getByRole('alert')).toContainText('The change was not saved');
});

test('the Administrator cannot reach the RCD', async ({ page, openApp }) => {
  await openApp(READY);
  await logIn(page, ADMIN);
  await page.evaluate(() => (window.location.hash = '#/collections'));
  await expect(page.getByRole('heading', { name: "This page isn't available" })).toBeVisible();
  await expect(page.getByRole('tab', { name: 'RCD' })).toHaveCount(0);
  expect((await calls(page)).filter((name) => name.includes('rcd'))).toEqual([]);
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  test(`the RCD fits ${size.width} x ${size.height} with larger text`, async ({
    page,
    openApp,
  }) => {
    const shot = async (name: string) => {
      if (!process.env.BTD_SHOTS) return;
      await page.screenshot({ path: `${process.env.BTD_SHOTS}/${name}-${size.width}.png` });
    };
    await page.setViewportSize(size);
    await openApp({ ...READY, receipts: 60, textSize: 'larger' });
    await logIn(page, TREASURER);
    await openRcds(page);
    await expectFitsWidth(page);
    await expectNoWindowScroll(page);
    await page.getByRole('button', { name: 'Check and continue' }).click();
    await expect(page.getByRole('button', { name: 'Post this RCD' })).toBeInViewport();
    await expectFitsWidth(page);
    await expectNoWindowScroll(page);
    await shot('rcd-preview');
    await page.getByRole('button', { name: 'Post this RCD' }).click();
    await expect(
      confirmDialog(page).getByRole('button', { name: 'Post', exact: true }),
    ).toBeInViewport();
    await confirmDialog(page).getByRole('button', { name: 'Post' }).click();
    await expect(page.getByRole('button', { name: 'Cancel this RCD' })).toBeInViewport();
    await page.getByRole('button', { name: 'Back to the list' }).click();
    await expect(page.getByRole('row', { name: /2026-12-0001/ })).toBeVisible();
    await expectFitsWidth(page);
    await shot('rcd-list');
  });
}

/** The number of pages in a PDF Chromium made, and whether each is A4 portrait. */
function pagesOf(pdf: Buffer): { count: number; a4: boolean } {
  const text = pdf.toString('latin1');
  const boxes = [...text.matchAll(/\/MediaBox\s*\[0 0 ([\d.]+) ([\d.]+)\]/g)];
  return {
    count: (text.match(/\/Type\s*\/Page\b/g) ?? []).length,
    a4:
      boxes.length > 0 &&
      boxes.every(
        (box) => Math.abs(Number(box[1]) - 595) < 2 && Math.abs(Number(box[2]) - 842) < 2,
      ),
  };
}

const printout = (page: Page) => page.locator('.printout');

test('a posted RCD prints alone on one A4 page with its print date, and a reprint is the same', async ({
  page,
  openApp,
}) => {
  await openApp({ ...READY, textSize: 'larger' });
  await page.evaluate(() => {
    window.print = () => document.body.setAttribute('data-printed', 'yes');
  });
  await logIn(page, TREASURER);
  await openRcds(page);
  // A preview is not a report yet, so it has no printout.
  await page.getByRole('button', { name: 'Check and continue' }).click();
  await expect(page.getByRole('button', { name: 'Post this RCD' })).toBeVisible();
  await expect(printout(page)).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Print' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Back to the list' }).click();

  await postUpTo(page, '2026-12-18');
  await expect(printout(page)).toBeHidden();
  await page.getByRole('button', { name: 'Print' }).click();
  await expect(page.locator('body')).toHaveAttribute('data-printed', 'yes');
  // It was read again just before printing, so the date and the deposits are current.
  const calls = await page.evaluate(
    () => (window as unknown as { __btdMock: { calls: string[] } }).__btdMock.calls,
  );
  expect(calls.slice(calls.lastIndexOf('post_rcd'))).toContain('get_rcd');

  await page.emulateMedia({ media: 'print' });
  await expect(printout(page)).toBeVisible();
  for (const text of [
    'Barangay Synthetic',
    'Report of Collections and Deposits',
    'Printed on December 18, 2026.',
    'RCD No. 2026-12-0001',
    'Total collections₱350.00',
    'B. Deposits',
    '0000058 to 0000200',
    'Tess Treasurer',
  ]) {
    await expect(printout(page)).toContainText(text);
  }
  // Nothing of the screen around it is printed.
  await expect(page.getByRole('navigation')).toHaveCount(0);
  await expect(page.getByRole('tab')).toHaveCount(0);
  await expect(page.getByRole('button')).toHaveCount(0);
  const first = await printout(page).innerText();
  const pdf = await page.pdf({
    preferCSSPageSize: true,
    ...(process.env.BTD_SHOTS ? { path: `${process.env.BTD_SHOTS}/rcd-short.pdf` } : {}),
  });
  expect(pagesOf(pdf)).toEqual({ count: 1, a4: true });

  await page.emulateMedia({ media: 'screen' });
  await page.getByRole('button', { name: 'Back to the list' }).click();
  await page.getByRole('button', { name: 'Open 2026-12-0001' }).click();
  await expect(page.getByRole('button', { name: 'Print' })).toBeVisible();
  await page.emulateMedia({ media: 'print' });
  expect(await printout(page).innerText()).toBe(first);
});

test('a long RCD flows over several pages with every receipt', async ({ page, openApp }) => {
  await openApp({ ...READY, receipts: 150 });
  await logIn(page, TREASURER);
  await openRcds(page);
  await postUpTo(page, '2026-12-18');
  await page.emulateMedia({ media: 'print' });
  // The width of A4 between the margins, at 96 pixels an inch.
  await page.setViewportSize({ width: 703, height: 1000 });
  await expectFitsWidth(page);
  await expect(printout(page).getByRole('row', { name: /Synthetic Payor/ })).toHaveCount(150);
  await expect(
    printout(page)
      .getByRole('row', { name: /0000200/ })
      .first(),
  ).toBeVisible();
  // No scroll area around the report cuts it off.
  const clipped = await printout(page).evaluate((element) => {
    for (let at = element.parentElement; at; at = at.parentElement) {
      if (at !== document.documentElement && getComputedStyle(at).overflowY !== 'visible') {
        return at.className || at.tagName;
      }
    }
    return '';
  });
  expect(clipped).toBe('');
  const pdf = await page.pdf({
    preferCSSPageSize: true,
    ...(process.env.BTD_SHOTS ? { path: `${process.env.BTD_SHOTS}/rcd-long.pdf` } : {}),
  });
  const pages = pagesOf(pdf);
  expect(pages.a4).toBe(true);
  // 150 receipts need more than two pages; many more would mean wasted or blank ones.
  expect(pages.count).toBeGreaterThan(2);
  expect(pages.count).toBeLessThan(9);
});

test('a cancelled RCD has no Print button and is marked if it is printed', async ({
  page,
  openApp,
}) => {
  await openApp(READY);
  await logIn(page, TREASURER);
  await openRcds(page);
  await postUpTo(page, '2026-12-18');
  await page.getByRole('button', { name: 'Cancel this RCD' }).click();
  await field(page, 'Reason').fill('Wrong date');
  await field(page, 'Reason').press('Enter');
  await page.getByRole('button', { name: 'Open 2026-12-0001' }).click();
  await expect(page.getByRole('heading', { name: 'RCD 2026-12-0001: Cancelled' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Print' })).toHaveCount(0);
  await page.emulateMedia({ media: 'print' });
  await expect(printout(page)).toContainText('CANCELLED: Wrong date');
});
