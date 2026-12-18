import { field, ADMIN, calls, ENCODER, expect, logIn, RECOVERY_CODE, test } from './fixtures';

const NEW_PASSWORD = 'new-synthetic-phrase-42';

test('a user who must change the password sees only the Change password screen', async ({
  page,
  openApp,
}) => {
  await openApp();
  await logIn(page, ENCODER);
  await expect(page.getByRole('heading', { name: 'Change your password' })).toBeVisible();
  await expect(page.getByRole('navigation', { name: 'Main menu' })).toHaveCount(0);
  await expect(field(page, 'Current password')).toBeFocused();

  await field(page, 'Current password').fill(ENCODER.password);
  await field(page, 'New password').fill(NEW_PASSWORD);
  await field(page, 'Type the new password again').fill('something-else');
  await page.getByRole('button', { name: 'Change password' }).click();
  await expect(page.getByText('The two new passwords are not the same.')).toBeVisible();
  expect(await calls(page)).not.toContain('change_password');

  await field(page, 'Current password').fill(ENCODER.password);
  await field(page, 'New password').fill(NEW_PASSWORD);
  await field(page, 'Type the new password again').fill(NEW_PASSWORD);
  await page.getByRole('button', { name: 'Change password' }).click();
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();
});

test('the strength meter is advisory and updates as you type', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ENCODER);
  const input = field(page, 'New password');
  await input.fill('short');
  await expect(page.getByText('Too short.')).toBeVisible();
  await input.fill('password123');
  await expect(page.getByText('Weak.')).toBeVisible();
  await input.fill('river mango lantern 7');
  await expect(page.getByText('Strong.')).toBeVisible();
});

test('a wrong current password shows the message from Rust', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ENCODER);
  await field(page, 'Current password').fill('not-it-at-all');
  await field(page, 'New password').fill(NEW_PASSWORD);
  await field(page, 'Type the new password again').fill(NEW_PASSWORD);
  await page.getByRole('button', { name: 'Change password' }).click();
  await expect(page.getByRole('alert')).toHaveText('The current password is incorrect.');
  await expect(field(page, 'Current password')).toHaveValue('');
});

test('a signed-in user can change the password from the header', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await page.getByRole('button', { name: 'Change password' }).click();
  await expect(page.getByRole('heading', { name: 'Change password' })).toBeVisible();
  await field(page, 'Current password').fill(ADMIN.password);
  await field(page, 'New password').fill(NEW_PASSWORD);
  await field(page, 'Type the new password again').fill(NEW_PASSWORD);
  await page.getByRole('main').getByRole('button', { name: 'Change password' }).click();
  await expect(page.getByText('Your password was changed.')).toBeVisible();
  await page.getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();
});

test('Forgot password: the new code is shown once and must be confirmed', async ({
  page,
  openApp,
}) => {
  await openApp();
  await page.getByRole('button', { name: 'Forgot password?' }).click();
  await expect(page.getByRole('heading', { name: 'Forgot password' })).toBeVisible();
  await expect(page.getByText('Ask your Administrator to reset your password.')).toBeVisible();

  await field(page, 'Username').fill('admin');
  await field(page, 'Recovery code').fill('WRONG-CODE0-00000-00000');
  await field(page, 'New password').fill(NEW_PASSWORD);
  await field(page, 'Type the new password again').fill(NEW_PASSWORD);
  await page.getByRole('button', { name: 'Set new password' }).click();
  await expect(page.getByRole('alert')).toHaveText('The username or recovery code is incorrect.');
  await expect(field(page, 'Recovery code')).toHaveValue('');

  await field(page, 'Recovery code').fill(RECOVERY_CODE);
  await field(page, 'New password').fill(NEW_PASSWORD);
  await field(page, 'Type the new password again').fill(NEW_PASSWORD);
  await page.getByRole('button', { name: 'Set new password' }).click();
  await expect(page.getByRole('heading', { name: 'Your password was changed' })).toBeVisible();
  await expect(page.getByLabel('New recovery code')).toHaveText('ZYXWV-TSRQP-NMKJH-GFEDC');

  const next = page.getByRole('button', { name: 'Continue to log in' });
  await expect(next).toBeDisabled();
  await page.getByLabel('I have printed this code and will keep it sealed.').check();
  await next.click();
  await expect(page.getByRole('heading', { name: 'Log in' })).toBeVisible();
  await expect(page.getByText('ZYXWV-TSRQP-NMKJH-GFEDC')).toHaveCount(0);

  await logIn(page, { username: 'admin', password: NEW_PASSWORD });
  await expect(page.getByRole('heading', { name: 'Dashboard' })).toBeVisible();
});

test('the Print button opens the print dialog', async ({ page, openApp }) => {
  await page.addInitScript(() => {
    (window as unknown as { printed: number }).printed = 0;
    window.print = () => {
      (window as unknown as { printed: number }).printed += 1;
    };
  });
  await openApp();
  await page.getByRole('button', { name: 'Forgot password?' }).click();
  await field(page, 'Username').fill('admin');
  await field(page, 'Recovery code').fill(RECOVERY_CODE);
  await field(page, 'New password').fill(NEW_PASSWORD);
  await field(page, 'Type the new password again').fill(NEW_PASSWORD);
  await page.getByRole('button', { name: 'Set new password' }).click();
  await page.getByRole('button', { name: 'Print the code' }).click();
  expect(await page.evaluate(() => (window as unknown as { printed: number }).printed)).toBe(1);
});
