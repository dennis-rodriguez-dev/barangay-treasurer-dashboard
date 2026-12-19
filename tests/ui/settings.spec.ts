import type { Page } from '@playwright/test';
import {
  ADMIN,
  ENCODER,
  TREASURER,
  calls,
  expect,
  expectFitsWidth,
  field,
  focused,
  logIn,
  test,
} from './fixtures';

// Settings (M1-10, decision 0010). The stand-in mimics the replies; the rules are tested in
// Rust (crates/storage/tests/settings_commands.rs).

async function openSettings(page: Page) {
  await page
    .getByRole('navigation', { name: 'Main menu' })
    .getByRole('link', { name: 'Settings' })
    .click();
  await expect(page.getByRole('heading', { name: 'Settings', level: 1 })).toBeVisible();
  await expect(page.getByRole('tab', { name: 'Barangay profile' })).toBeVisible();
}

function tab(page: Page, name: string) {
  return page.getByRole('tablist', { name: 'Settings' }).getByRole('tab', { name });
}

test('only the Administrator has Settings in the menu', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, TREASURER);
  const menu = page.getByRole('navigation', { name: 'Main menu' });
  await expect(menu.getByRole('link', { name: 'Fiscal years' })).toBeVisible();
  await expect(menu.getByRole('link', { name: 'Settings' })).toHaveCount(0);
  await page.evaluate(() => (window.location.hash = '#/settings'));
  await expect(page.getByRole('heading', { name: "This page isn't available" })).toBeVisible();
  expect(await calls(page)).not.toContain('get_settings');
});

test('the encoder sees neither Settings nor Fiscal years', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ENCODER);
  // The encoder must change the password first; the menu is not shown yet.
  await expect(page.getByRole('navigation', { name: 'Main menu' })).toHaveCount(0);
});

test('barangay profile: saved by keyboard, and the header shows the new name', async ({
  page,
  openApp,
}) => {
  await openApp();
  await logIn(page, ADMIN);
  await expect(page.getByRole('banner')).toContainText('Barangay profile not set up');
  await openSettings(page);
  await expect(page.getByText('The barangay profile is not set up yet.')).toBeVisible();

  // A required field left empty: Rust's message is shown and nothing changes.
  await field(page, 'Barangay name').fill('Barangay Synthetic');
  await field(page, 'Barangay name').press('Enter');
  await expect(page.getByRole('alert')).toHaveText(
    'The city or municipality is required. Nothing was changed.',
  );

  await field(page, 'City or municipality').fill('Sample City');
  await page.keyboard.press('Tab');
  await page.keyboard.type('Sample Province');
  await page.keyboard.press('Tab');
  await page.keyboard.type('Region Sample');
  await page.keyboard.press('Enter');
  await expect(
    page.getByRole('status').filter({ hasText: 'Barangay profile saved.' }),
  ).toBeVisible();
  await expect(page.getByRole('banner')).toContainText('Barangay Synthetic');
  await expect(page.getByText('The barangay profile is not set up yet.')).toHaveCount(0);
  expect(await calls(page)).toContain('save_barangay_profile');
});

test('tabs move with the arrow keys and each tab saves', async ({ page, openApp }) => {
  await openApp({ barangayName: 'Barangay Synthetic' });
  await logIn(page, ADMIN);
  await openSettings(page);
  await tab(page, 'Barangay profile').focus();

  // Signatories.
  await page.keyboard.press('ArrowRight');
  await expect(tab(page, 'Signatories')).toBeFocused();
  await page.keyboard.press('Tab');
  expect(await focused(page)).toBe('input:Punong Barangay');
  await page.keyboard.type('Pedro Sample');
  await page.keyboard.press('Tab');
  await page.keyboard.type('Teresa Sample');
  await page.keyboard.press('Enter');
  await expect(page.getByText('Signatories saved.')).toBeVisible();

  // Security: the new time applies from the next sign-in.
  await tab(page, 'Signatories').focus();
  await page.keyboard.press('ArrowRight');
  await expect(tab(page, 'Security')).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByText('After 5 wrong passwords in a row')).toBeVisible();
  const minutes = page.getByRole('textbox', { name: /Lock the screen after/ });
  await minutes.fill('0');
  await minutes.press('Enter');
  await expect(page.getByRole('alert')).toContainText('use 1 to 60 minutes');
  await minutes.fill('15');
  await minutes.press('Enter');
  await expect(page.getByText('The new time applies from the next sign-in.')).toBeVisible();

  // Numbering: provisional, with the preview Rust returns.
  await tab(page, 'Security').focus();
  await page.keyboard.press('ArrowRight');
  await expect(page.getByText('Provisional.')).toBeVisible();
  await expect(page.getByText('2027-03-0045').first()).toBeVisible();
  await field(page, 'RCD number format').fill('RCD-{YYYY}');
  await field(page, 'RCD number format').press('Enter');
  await expect(page.getByRole('alert')).toContainText('must contain {YYYY} and {SERIAL}');
  await field(page, 'RCD number format').fill('RCD-{YYYY}-{SERIAL}');
  await field(page, 'RCD serial digits').fill('5');
  await field(page, 'RCD serial digits').press('Enter');
  await expect(page.getByText('Number formats saved.')).toBeVisible();
  await expect(page.getByText('RCD-2027-00045')).toBeVisible();

  // Display, reached with End.
  await tab(page, 'Numbering').focus();
  await page.keyboard.press('End');
  await expect(tab(page, 'Display')).toBeFocused();
  await page.getByRole('radio', { name: 'Larger' }).check();
  await page.getByRole('button', { name: 'Save text size' }).press('Enter');
  await expect(page.getByText('Text size saved.')).toBeVisible();
  await expect(page.locator('html')).toHaveClass(/text-larger/);

  expect(await calls(page)).toEqual(
    expect.arrayContaining([
      'save_signatories',
      'save_security_settings',
      'save_numbering',
      'save_display',
    ]),
  );
});

test('signatories wait for the barangay profile', async ({ page, openApp }) => {
  await openApp();
  await logIn(page, ADMIN);
  await openSettings(page);
  await tab(page, 'Signatories').click();
  await expect(
    page.getByText('Save the barangay profile first, then add the signatories.'),
  ).toBeVisible();
  await field(page, 'Punong Barangay').fill('Pedro Sample');
  await field(page, 'Punong Barangay').press('Enter');
  await expect(page.getByRole('alert')).toHaveText(
    'Save the barangay profile first. Nothing was changed.',
  );
});

test('a read-only session shows the refusal and saves nothing', async ({ page, openApp }) => {
  await openApp({ auditBroken: true, barangayName: 'Barangay Synthetic' });
  await logIn(page, ADMIN);
  await openSettings(page);
  await field(page, 'Barangay name').fill('Another Name');
  await field(page, 'Barangay name').press('Enter');
  await expect(page.getByRole('main').getByRole('alert')).toContainText(
    'did not pass its tamper check',
  );
  await expect(page.getByRole('banner')).toContainText('Barangay Synthetic');
});

for (const size of [
  { width: 1366, height: 690 },
  { width: 1024, height: 600 },
]) {
  for (const textSize of ['normal', 'larger'] as const) {
    test(`every Settings tab fits ${size.width} x ${size.height} with ${textSize} text`, async ({
      page,
      openApp,
    }) => {
      await page.setViewportSize(size);
      await openApp({ barangayName: 'Barangay Synthetic', textSize });
      await logIn(page, ADMIN);
      await openSettings(page);
      for (const name of ['Barangay profile', 'Signatories', 'Security', 'Numbering', 'Display']) {
        await tab(page, name).click();
        await expect(tab(page, name)).toHaveAttribute('aria-selected', 'true');
        await expectFitsWidth(page);
        await expect(page.getByRole('button', { name: /^Save / })).toBeVisible();
      }
    });
  }
}
