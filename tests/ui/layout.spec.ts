import { ADMIN, ENCODER, expect, expectFitsWidth, logIn, test } from './fixtures';

// The viewport is 1366 x 690: a 1366 x 768 screen less the Windows taskbar and title bar.

test('Login and the database status fit 1366 x 768', async ({ page, openApp }) => {
  await openApp({ devProfile: 'check' });
  await expect(page.getByRole('button', { name: 'Log in' })).toBeInViewport();
  await expectFitsWidth(page);
});

test('the shell fits 1366 x 768 with a long barangay name and every banner', async ({
  page,
  openApp,
}) => {
  await openApp({
    barangayName:
      'Barangay San Isidro Labrador Poblacion Norte, Municipality of Synthetic, Province of Sample',
    devProfile: 'check',
    auditBroken: true,
  });
  await logIn(page, ADMIN);
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeInViewport();
  await expect(page.getByRole('button', { name: 'Lock' })).toBeInViewport();
  await expectFitsWidth(page);
});

test('Change password, Lock and Forgot password fit 1366 x 768', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ENCODER);
  await expect(page.getByRole('button', { name: 'Change password' })).toBeInViewport();
  await expectFitsWidth(page);
  await page.getByRole('button', { name: 'Log out' }).click();

  await logIn(page, ADMIN);
  await page.getByRole('button', { name: 'Lock' }).click();
  await expect(page.getByRole('button', { name: 'Unlock' })).toBeInViewport();
  await expectFitsWidth(page);

  await page.getByRole('button', { name: 'Forgot password?' }).click();
  await expect(page.getByRole('button', { name: 'Set new password' })).toBeVisible();
  await expectFitsWidth(page);
});

test('the shell still fits at the smallest window size, 1024 x 600', async ({ page, openApp }) => {
  await page.setViewportSize({ width: 1024, height: 600 });
  await openApp({ barangayName: 'Barangay Synthetic' });
  await logIn(page, ADMIN);
  await expect(page.getByRole('button', { name: 'Lock' })).toBeInViewport();
  await expectFitsWidth(page);
});
