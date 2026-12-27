import { field, ADMIN, ENCODER, expect, focused, test, TREASURER } from './fixtures';

test('keyboard only: log in, move around the shell, lock and unlock', async ({ page, openApp }) => {
  await openApp();
  // The cursor starts in the username field.
  await expect(field(page, 'Username')).toBeFocused();
  await page.keyboard.type(TREASURER.username);
  await page.keyboard.press('Tab');
  expect(await focused(page)).toBe('input:Password');
  await page.keyboard.type(TREASURER.password);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();

  // Tab order: skip link, menu, then the header buttons. The page itself has no controls yet.
  const order: string[] = [];
  for (let step = 0; step < 17; step += 1) {
    await page.keyboard.press('Tab');
    order.push(await focused(page));
  }
  expect(order).toEqual([
    'a:Skip to main content',
    'a:Dashboard',
    'a:Collections',
    'a:Deposits',
    'a:Cashbook',
    'a:Budget',
    'a:Disbursements',
    'a:Suppliers',
    'a:Fiscal years',
    'a:Funds',
    'a:Chart of accounts',
    'a:Audit log',
    'a:Backup',
    'a:About',
    'button:Change password',
    'button:Log out',
    'button:Lock',
  ]);

  // The skip link jumps to the page content.
  for (let step = 0; step < 16; step += 1) {
    await page.keyboard.press('Shift+Tab');
  }
  expect(await focused(page)).toBe('a:Skip to main content');
  await page.keyboard.press('Enter');
  await expect(page.locator('#main-content')).toBeFocused();
  expect(page.url()).not.toContain('main-content');

  // Lock with the keyboard, then unlock: the cursor is already in the password field.
  await page.getByRole('button', { name: 'Lock' }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Screen locked' })).toBeVisible();
  await page.keyboard.type(TREASURER.password);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();
});

test('keyboard only: forced password change', async ({ page, openApp }) => {
  await openApp();
  await expect(field(page, 'Username')).toBeFocused();
  await page.keyboard.type(ENCODER.username);
  await page.keyboard.press('Tab');
  await page.keyboard.type(ENCODER.password);
  await page.keyboard.press('Enter');
  await expect(field(page, 'Current password')).toBeFocused();
  await page.keyboard.type(ENCODER.password);
  await page.keyboard.press('Tab'); // Show
  await page.keyboard.press('Tab');
  await page.keyboard.type('new-synthetic-phrase-42');
  await page.keyboard.press('Tab'); // Show
  await page.keyboard.press('Tab');
  await page.keyboard.type('new-synthetic-phrase-42');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();
});

test('keyboard only: the Show button reveals and hides the password', async ({ page, openApp }) => {
  await openApp();
  await expect(field(page, 'Username')).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.type(ADMIN.password);
  await page.keyboard.press('Tab');
  expect(await focused(page)).toBe('button:Show password');
  await page.keyboard.press('Space');
  await expect(field(page, 'Password')).toHaveAttribute('type', 'text');
  await page.keyboard.press('Space');
  await expect(field(page, 'Password')).toHaveAttribute('type', 'password');
});

test('every control shows a visible focus ring', async ({ page, openApp }) => {
  await openApp();
  await expect(field(page, 'Username')).toBeFocused();
  for (let step = 0; step < 5; step += 1) {
    await page.keyboard.press('Tab');
    const outline = await page.evaluate(() => {
      const element = document.activeElement;
      return element ? getComputedStyle(element).outlineStyle : 'none';
    });
    expect(outline, await focused(page)).not.toBe('none');
  }
});
