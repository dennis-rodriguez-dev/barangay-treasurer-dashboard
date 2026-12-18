import { ADMIN, calls, expect, logIn, test } from './fixtures';

async function activityCalls(page: Parameters<typeof calls>[0]) {
  return (await calls(page)).filter((call) => call === 'record_activity').length;
}

test('real input postpones the auto-lock at most once a minute', async ({ page, openApp }) => {
  await page.clock.install();
  await openApp();
  await logIn(page, ADMIN);
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();
  expect(await activityCalls(page)).toBe(0);

  await page.clock.fastForward(61_000);
  await page.keyboard.press('Tab');
  await page.keyboard.press('Tab');
  await page.mouse.click(700, 400);
  await expect.poll(() => activityCalls(page)).toBe(1);

  await page.clock.fastForward(30_000);
  await page.keyboard.press('Tab');
  expect(await activityCalls(page)).toBe(1);

  await page.clock.fastForward(31_000);
  await page.mouse.click(700, 400);
  await expect.poll(() => activityCalls(page)).toBe(2);
});

test('timers and session checks never count as activity', async ({ page, openApp }) => {
  await page.clock.install();
  await openApp();
  await logIn(page, ADMIN);
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();
  await page.clock.runFor(5 * 60_000);
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  const log = await calls(page);
  expect(log.filter((call) => call === 'get_session').length).toBeGreaterThan(5);
  expect(log).not.toContain('record_activity');
});

test('no activity is recorded before login', async ({ page, openApp }) => {
  await openApp();
  await page.keyboard.type('someone');
  await page.mouse.click(10, 10);
  expect(await calls(page)).not.toContain('record_activity');
});
