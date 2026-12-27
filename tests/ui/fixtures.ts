import { test as base, expect, type Page } from '@playwright/test';

/** Synthetic accounts known to the stand-in (src/test-support/mock-commands.ts). */
export const ADMIN = { username: 'admin', password: 'synthetic-admin-pass' };
export const TREASURER = { username: 'treasurer', password: 'synthetic-treasurer-pass' };
export const ENCODER = { username: 'encoder', password: 'synthetic-encoder-pass' };
export const RECOVERY_CODE = 'abcde fghjk-mnpqr stvwx';
/** The temporary password the stand-in hands out after creating an account or a reset. */
export const TEMPORARY_PASSWORD = 'TEMP7K2M9QX4';

/** The password typed for a backup file. */
export const BACKUP_PASSWORD = 'synthetic-backup-phrase';

/** Every password the tests type, which must never reach the console or the address. */
const SECRETS = [
  ADMIN.password,
  TREASURER.password,
  ENCODER.password,
  'new-synthetic-phrase-42',
  'something-else-42',
  TEMPORARY_PASSWORD,
  BACKUP_PASSWORD,
];

export interface MockConfig {
  databaseHealth?: 'ready' | 'error';
  auditBroken?: boolean;
  devProfile?: string | null;
  barangayName?: string | null;
  galleryInMenu?: boolean;
  autoLockMinutes?: number;
  widgets?: { key: string; title: string }[];
  textSize?: 'normal' | 'larger';
  fiscalYears?: number[];
  fundTemplateLoaded?: boolean;
  usedFunds?: string[];
  accountSeedLoaded?: boolean;
  usedAccounts?: string[];
  auditEntries?: number;
  collectionsReady?: boolean;
  receipts?: number;
  depositsReady?: boolean;
  rcdPosted?: boolean;
  startMonth?: number;
  bankCredits?: number;
  monthsClosed?: number;
  budgetItems?: number;
  vouchers?: number;
  suppliers?: number;
  treasurerName?: string;
  punongBarangayName?: string;
  setupNeeded?: boolean;
  backupPickCancelled?: boolean;
  restoreOffered?: boolean;
}

interface Fixtures {
  /** Opens the app with the stand-in configured. */
  openApp: (config?: MockConfig) => Promise<void>;
}

/**
 * The test with automatic checks after every test: no request left the app (offline), and no
 * typed password appeared in the console or the address bar.
 */
export const test = base.extend<Fixtures>({
  openApp: async ({ page }, use) => {
    const outside: string[] = [];
    const consoleText: string[] = [];
    page.on('request', (request) => {
      const url = new URL(request.url());
      if (!['localhost', '127.0.0.1'].includes(url.hostname) && url.protocol !== 'data:') {
        outside.push(request.url());
      }
    });
    page.on('console', (message) => consoleText.push(message.text()));

    await use(async (config = {}) => {
      await page.addInitScript((value) => {
        (window as unknown as { __btdMockConfig: unknown }).__btdMockConfig = value;
      }, config);
      await page.goto('/');
      // The stand-in loads before the app mounts; wait for both, so no test races the start.
      await page.waitForFunction(
        () => 'calls' in ((window as { __btdMock?: object }).__btdMock ?? {}),
      );
      await page.locator('#app > *').first().waitFor();
    });

    expect(outside, 'requests outside the app').toEqual([]);
    const seen = [...consoleText, page.url()].join('\n');
    for (const secret of SECRETS) {
      expect(seen.includes(secret), 'a password appeared in the console or the address').toBe(
        false,
      );
    }
  },
});

export { expect };

/** Logs in through the Login screen with the mouse-free path: type, then Enter. */
export async function logIn(page: Page, user: { username: string; password: string }) {
  await field(page, 'Username').fill(user.username);
  await field(page, 'Password').fill(user.password);
  await field(page, 'Password').press('Enter');
}

/** The commands the UI called, in order. */
export async function calls(page: Page): Promise<string[]> {
  return page.evaluate(
    () => (window as unknown as { __btdMock: { calls: string[] } }).__btdMock.calls,
  );
}

/** Ends the session as the auto-lock would, without the UI knowing. */
export async function expireSession(page: Page) {
  await page.evaluate(() =>
    (window as unknown as { __btdMock: { expireSession(): void } }).__btdMock.expireSession(),
  );
}

/** Makes the next call of `command` fail with `message`, once. */
export async function failNext(page: Page, command: string, message: string) {
  await page.evaluate(
    ([name, text]) =>
      (
        window as unknown as { __btdMock: { failNext(c: string, m: string): void } }
      ).__btdMock.failNext(name!, text!),
    [command, message],
  );
}

/** Makes the stand-in's `get_dashboard` fail with `message`, or work again with null. */
export async function failDashboard(page: Page, message: string | null) {
  await page.evaluate(
    (value) =>
      (
        window as unknown as { __btdMock: { failDashboard(m: string | null): void } }
      ).__btdMock.failDashboard(value),
    message,
  );
}

/** Calls the dashboard refresh hook, as a posting screen would after a successful post. */
export async function notifyDataChanged(page: Page) {
  await page.evaluate(() =>
    (
      window as unknown as { __btdMock: { notifyDataChanged(): void } }
    ).__btdMock.notifyDataChanged(),
  );
}

/** Fails if the page scrolls sideways or anything sticks out past the right edge. */
export async function expectFitsWidth(page: Page) {
  const overflow = await page.evaluate(() => {
    const root = document.documentElement;
    const wide = [...document.querySelectorAll<HTMLElement>('body *')]
      .filter((element) => element.getBoundingClientRect().right > root.clientWidth + 1)
      .map((element) => element.tagName + (element.className ? `.${element.className}` : ''));
    return { scroll: root.scrollWidth - root.clientWidth, wide };
  });
  expect(overflow.scroll, 'horizontal scrolling').toBeLessThanOrEqual(0);
  expect(overflow.wide, 'elements past the right edge').toEqual([]);
}

/**
 * Fails if the window itself scrolls up and down. The shell fills the window and only its own
 * scroll areas (the page and its tables) may scroll, so the window must never be taller than it.
 */
export async function expectNoWindowScroll(page: Page) {
  const extra = await page.evaluate(() => {
    const root = document.documentElement;
    return Math.max(root.scrollHeight, document.body.scrollHeight) - root.clientHeight;
  });
  expect(extra, 'window scrolls up and down').toBeLessThanOrEqual(0);
}

/** The element that has the keyboard focus, described for assertions. */
export async function focused(page: Page): Promise<string> {
  return page.evaluate(() => {
    const element = document.activeElement as HTMLElement | null;
    if (!element) return '';
    const label =
      element.getAttribute('aria-label') ??
      (element.id ? document.querySelector(`label[for="${element.id}"]`)?.textContent : null) ??
      element.textContent ??
      '';
    return `${element.tagName.toLowerCase()}:${label.trim()}`;
  });
}

/** A text or password field by its exact label (not its Show button). */
export function field(page: Page, label: string) {
  return page.getByRole('textbox', { name: label, exact: true });
}

/** The number of pages in a PDF Chromium made, and whether each is A4 portrait. */
export function pagesOf(pdf: Buffer): { count: number; a4: boolean } {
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
