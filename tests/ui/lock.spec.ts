import { field, ADMIN, calls, expect, expireSession, logIn, test, TREASURER } from './fixtures';

test('the Lock button locks, and unlocking is a login of the same user', async ({
  page,
  openApp,
}) => {
  await openApp();
  await logIn(page, TREASURER);
  await page.getByRole('button', { name: 'Lock' }).click();
  await expect(page.getByRole('heading', { name: 'Screen locked' })).toBeVisible();
  await expect(page.getByText('Tomas Treasurer')).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toHaveCount(0);
  await expect(field(page, 'Password')).toBeFocused();

  await field(page, 'Password').fill('wrong-password');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toHaveText('The username or password is incorrect.');

  await field(page, 'Password').fill(TREASURER.password);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();
  const log = await calls(page);
  expect(log.filter((call) => call === 'login')).toHaveLength(3);
  expect(log).toContain('lock');
});

test('an auto-lock found by the session check shows the Lock screen', async ({ page, openApp }) => {
  await page.clock.install();
  await openApp({ autoLockMinutes: 10 });
  await logIn(page, ADMIN);
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();
  await expireSession(page);
  await page.clock.fastForward(31_000);
  await expect(page.getByRole('heading', { name: 'Screen locked' })).toBeVisible();
  await expect(page.getByText('Locked after 10 minutes without activity.')).toBeVisible();
});

test('returning to the window checks the session at once', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();
  await expireSession(page);
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(page.getByRole('heading', { name: 'Screen locked' })).toBeVisible();
});

test('"Sign in as someone else" goes to the Login screen', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await page.getByRole('button', { name: 'Lock' }).click();
  await page.getByRole('button', { name: 'Sign in as someone else' }).click();
  await expect(page.getByRole('heading', { name: 'Log in' })).toBeVisible();
  await logIn(page, TREASURER);
  await expect(page.getByRole('banner')).toContainText('Tomas Treasurer');
});
