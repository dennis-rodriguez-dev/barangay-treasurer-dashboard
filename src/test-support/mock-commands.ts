/**
 * UI tests only. A synthetic stand-in for the Rust commands, installed with Tauri's own
 * `mockIPC` when the UI runs in `vite --mode e2e` (Playwright). It mimics what the commands
 * return so the screens can be tested in a browser; it is never part of the app. The real rules
 * are tested in Rust (crates/storage/tests/command_guard.rs).
 *
 * Tests set `window.__btdMockConfig` before the page loads, and drive or inspect the stand-in
 * through `window.__btdMock`.
 */
import { mockIPC } from '@tauri-apps/api/mocks';
import type {
  CommandError,
  CommandErrorKind,
  DashboardInfo,
  FiscalYearInfo,
  FiscalYearsInfo,
  MenuEntry,
  NumberPatternInfo,
  SecuritySettingsInfo,
  SessionInfo,
  SettingsInfo,
  WidgetEntry,
} from '../lib/api/generated/commands';
import { notifyDataChanged } from '../lib/dashboard/refresh.svelte';
import type { DatabaseStatus } from '../lib/database';

/** A marker a CI check looks for in dist/, to prove this file never ships. */
export const TEST_ONLY_MARKER = 'btd-test-only-mock-commands';

interface MockUser {
  username: string;
  fullName: string;
  role: string;
  roleName: string;
  password: string;
  mustChangePassword: boolean;
  recoveryCode?: string;
  failures: number;
  /** The auto-lock time of the open session, fixed at sign-in. */
  autoLockMinutes?: number;
}

export interface MockConfig {
  databaseHealth?: 'ready' | 'error';
  auditBroken?: boolean;
  devProfile?: string | null;
  barangayName?: string | null;
  /** Adds the debug-only component gallery to the menu. */
  galleryInMenu?: boolean;
  autoLockMinutes?: number;
  /** The widgets `get_dashboard` lists (none by default, as in release builds today). */
  widgets?: WidgetEntry[];
  /** The saved text size, `normal` (default) or `larger`. */
  textSize?: string;
  /** Fiscal years that already exist. */
  fiscalYears?: number[];
}

interface MockControl {
  /** Every command the UI called, in order. */
  calls: string[];
  /** Ends the session as the auto-lock would. */
  expireSession(): void;
  /** Makes the next `get_dashboard` calls fail with this message, or succeed again with null. */
  failDashboard(message: string | null): void;
  /** The dashboard refresh hook, as a posting screen would call it. */
  notifyDataChanged(): void;
  marker: string;
}

declare global {
  interface Window {
    __btdMockConfig?: MockConfig;
    __btdMock?: MockControl;
  }
}

const config: MockConfig = window.__btdMockConfig ?? {};

const users: MockUser[] = [
  {
    username: 'admin',
    fullName: 'Ana Administrator',
    role: 'administrator',
    roleName: 'Administrator',
    password: 'synthetic-admin-pass',
    mustChangePassword: false,
    recoveryCode: 'ABCDEFGHJKMNPQRSTVWX',
    failures: 0,
  },
  {
    username: 'treasurer',
    fullName: 'Tomas Treasurer',
    role: 'treasurer',
    roleName: 'Treasurer',
    password: 'synthetic-treasurer-pass',
    mustChangePassword: false,
    failures: 0,
  },
  {
    username: 'encoder',
    fullName: 'Elena Encoder',
    role: 'encoder',
    roleName: 'Encoder',
    password: 'synthetic-encoder-pass',
    mustChangePassword: true,
    failures: 0,
  },
];

let signedIn: MockUser | null = null;
let ended = false;
let dashboardFailure: string | null = null;
const calls: string[] = [];

// Settings and fiscal years (M1-10). The real rules are tested in Rust
// (crates/storage/tests/settings_commands.rs); this only mimics the replies.
let profile: SettingsInfo['profile'] = config.barangayName
  ? {
      barangayName: config.barangayName,
      municipality: 'Sample City',
      province: 'Sample Province',
      region: 'Sample Region',
      address: '',
      contact: '',
    }
  : null;
let signatories = { punongBarangayName: '', treasurerName: '' };
let rcd = { pattern: '{YYYY}-{MM}-{SERIAL}', digits: '4' };
let dv = { pattern: '{YYYY}-{MM}-{SERIAL}', digits: '4' };
let textSize = config.textSize ?? 'normal';
let savedAutoLock = config.autoLockMinutes ?? 10;
const LAST_YEAR = 2027;
const MONTHS = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
];
const fiscalYears: FiscalYearInfo[] = [];

function refuse(kind: CommandErrorKind, message: string): CommandError {
  return { kind, message };
}

const standard = {
  notSignedIn: refuse('notSignedIn', 'Log in first.'),
  sessionEnded: refuse('sessionEnded', 'Your session has ended. Log in again.'),
  failedLogin: refuse('failed', 'The username or password is incorrect.'),
};

function databaseStatus(): DatabaseStatus {
  const error = config.databaseHealth === 'error';
  return {
    health: error ? 'error' : 'ready',
    message: error
      ? 'The database key could not be read. Nothing was changed.'
      : 'The database was opened and passed its integrity check.',
    created: false,
    openMicroseconds: error ? null : 41_000,
    checkMicroseconds: error ? null : 3_000,
    problemCount: 0,
    schemaVersion: error ? null : 2,
    upgradedFrom: null,
    safetyCopy: null,
    audit: {
      state: error ? 'notChecked' : config.auditBroken ? 'broken' : 'intact',
      entries: error ? null : 12,
      checkMicroseconds: error ? null : 900,
      problem: config.auditBroken
        ? 'The audit log failed its tamper check: entry 3 changed.'
        : null,
    },
    devProfile: config.devProfile ?? null,
    roleMatrixProblem: null,
  };
}

function sessionInfo(user: MockUser): SessionInfo {
  // The same order and roles as `menu_for` in Rust (crates/core/src/navigation.rs).
  const menu: MenuEntry[] = [{ key: 'dashboard', label: 'Dashboard' }];
  if (user.role === 'treasurer') {
    menu.push({ key: 'fiscal-years', label: 'Fiscal years' });
  }
  if (user.role === 'administrator') {
    menu.push({ key: 'settings', label: 'Settings' });
  }
  if (config.galleryInMenu) {
    menu.push({ key: 'component-gallery', label: 'Component gallery (development)' });
  }
  return {
    user: {
      id: users.indexOf(user) + 1,
      username: user.username,
      fullName: user.fullName,
      role: user.role,
      roleName: user.roleName,
    },
    permissions: ['dashboard.view'],
    features: [],
    readOnly: config.auditBroken ?? false,
    mustChangePassword: user.mustChangePassword,
    autoLockMinutes: user.autoLockMinutes ?? savedAutoLock,
    barangayName: profile?.barangayName ?? null,
    menu,
    textSize,
  };
}

/** The session check the Rust guard does first. */
function guard(changesNothingBeforePasswordChange = true): MockUser {
  if (ended) {
    ended = false;
    signedIn = null;
    throw standard.sessionEnded;
  }
  if (!signedIn) {
    throw standard.notSignedIn;
  }
  if (signedIn.mustChangePassword && !changesNothingBeforePasswordChange) {
    throw refuse('passwordChangeRequired', 'Change your password first.');
  }
  return signedIn;
}

function dashboardInfo(): DashboardInfo {
  return {
    today: '2026-12-18',
    todayLabel: 'Friday, 18 December 2026',
    widgets: config.widgets ?? [],
  };
}

function preview(pattern: string, digits: string): NumberPatternInfo {
  const serial = '45'.padStart(Number(digits), '0');
  return {
    pattern,
    serialDigits: Number(digits),
    preview: pattern.replace('{YYYY}', '2027').replace('{MM}', '03').replace('{SERIAL}', serial),
  };
}

function settingsInfo(): SettingsInfo {
  return {
    profile,
    signatories,
    rcdNumbering: preview(rcd.pattern, rcd.digits),
    dvNumbering: preview(dv.pattern, dv.digits),
    textSize,
  };
}

function securityInfo(): SecuritySettingsInfo {
  return {
    autoLockMinutes: savedAutoLock,
    minAutoLockMinutes: 1,
    maxAutoLockMinutes: 60,
    lockoutAttempts: 5,
    lockoutMinutes: 5,
  };
}

function fiscalYearsInfo(): FiscalYearsInfo {
  return {
    years: [...fiscalYears].sort((a, b) => b.year - a.year),
    firstYear: 2000,
    lastYear: LAST_YEAR,
  };
}

function addFiscalYear(year: number): void {
  const pad = (n: number) => String(n).padStart(2, '0');
  fiscalYears.push({
    year,
    startDate: `${year}-01-01`,
    endDate: `${year}-12-31`,
    status: 'Open',
    periods: MONTHS.map((name, index) => {
      // Day 0 of the next month is the last day of this one.
      const last = new Date(Date.UTC(year, index + 1, 0)).getUTCDate();
      return {
        month: index + 1,
        label: `${name} ${year}`,
        startDate: `${year}-${pad(index + 1)}-01`,
        endDate: `${year}-${pad(index + 1)}-${pad(last)}`,
        status: 'Open',
      };
    }),
  });
}

for (const year of config.fiscalYears ?? []) {
  addFiscalYear(year);
}

/** The guard for the new commands: the role that has the permission, and no saving read-only. */
function guardFor(role: string, saves: boolean): void {
  const user = guard(false);
  if (user.role !== role) {
    throw refuse('permissionDenied', 'Your role does not allow this.');
  }
  if (saves && config.auditBroken) {
    throw refuse(
      'readOnly',
      'The change was not saved because the audit log did not pass its tamper check. The database was not changed. Ask for help.',
    );
  }
}

const NUMBER_PATTERN = /^(?:[A-Za-z0-9/-]|\{YYYY\}|\{MM\}|\{SERIAL\})+$/;

function checkPattern(name: string, pattern: string, digits: string): void {
  if (
    !NUMBER_PATTERN.test(pattern) ||
    !pattern.includes('{YYYY}') ||
    !pattern.includes('{SERIAL}')
  ) {
    throw refuse(
      'failed',
      `The ${name} number format is not valid: it must contain {YYYY} and {SERIAL}. Nothing was changed.`,
    );
  }
  if (!/^[3-6]$/.test(digits)) {
    throw refuse(
      'failed',
      `The ${name} serial digits is not valid: use 3 to 6. Nothing was changed.`,
    );
  }
}

function normalizeCode(code: string): string {
  return code.replace(/[\s-]/g, '').toUpperCase();
}

type Args = Record<string, unknown> | undefined;
type Request = Record<string, string>;

function handle(command: string, args: Args): unknown {
  calls.push(command);
  if (config.databaseHealth === 'error' && command !== 'get_database_status') {
    throw refuse(
      'databaseUnavailable',
      'The database is not open. Restart the app; if this continues, ask for help.',
    );
  }
  const request = (args?.request ?? {}) as Request;
  switch (command) {
    case 'get_database_status':
      return databaseStatus();
    case 'login': {
      const user = users.find((u) => u.username === request.username?.toLowerCase());
      if (user && user.failures >= 5) {
        throw refuse(
          'failed',
          'This account is locked after 5 failed attempts. Try again in 5 minute(s).',
        );
      }
      if (!user || user.password !== request.password) {
        if (user) user.failures += 1;
        throw standard.failedLogin;
      }
      user.failures = 0;
      user.autoLockMinutes = savedAutoLock;
      signedIn = user;
      ended = false;
      return sessionInfo(user);
    }
    case 'reset_password_with_recovery_code': {
      const user = users.find((u) => u.username === request.username?.toLowerCase());
      if (!user?.recoveryCode || normalizeCode(request.recoveryCode ?? '') !== user.recoveryCode) {
        throw refuse('failed', 'The username or recovery code is incorrect.');
      }
      if ((request.newPassword ?? '').length < 8) {
        throw refuse('failed', 'The password must have at least 8 characters.');
      }
      user.password = request.newPassword ?? '';
      user.recoveryCode = 'ZYXWVTSRQPNMKJHGFEDC';
      return { newRecoveryCode: 'ZYXWV-TSRQP-NMKJH-GFEDC' };
    }
    case 'get_session':
      return sessionInfo(guard());
    case 'record_activity':
      guard();
      return null;
    case 'get_dashboard':
      guard(false);
      if (dashboardFailure) {
        throw refuse('failed', dashboardFailure);
      }
      return dashboardInfo();
    case 'lock':
    case 'logout':
      guard();
      signedIn = null;
      return null;
    case 'change_password': {
      const user = guard();
      if (request.currentPassword !== user.password) {
        throw refuse('failed', 'The current password is incorrect.');
      }
      if ((request.newPassword ?? '').length < 8) {
        throw refuse('failed', 'The password must have at least 8 characters.');
      }
      user.password = request.newPassword ?? '';
      user.mustChangePassword = false;
      return null;
    }
    case 'get_settings':
      guardFor('administrator', false);
      return settingsInfo();
    case 'save_barangay_profile': {
      guardFor('administrator', true);
      for (const [key, label] of [
        ['barangayName', 'barangay name'],
        ['municipality', 'city or municipality'],
        ['province', 'province'],
        ['region', 'region'],
      ]) {
        if (!(request[key] ?? '').trim()) {
          throw refuse('failed', `The ${label} is required. Nothing was changed.`);
        }
      }
      profile = {
        barangayName: request.barangayName.trim(),
        municipality: request.municipality.trim(),
        province: request.province.trim(),
        region: request.region.trim(),
        address: (request.address ?? '').trim(),
        contact: (request.contact ?? '').trim(),
      };
      return settingsInfo();
    }
    case 'save_signatories':
      guardFor('administrator', true);
      if (!profile) {
        throw refuse('failed', 'Save the barangay profile first. Nothing was changed.');
      }
      signatories = {
        punongBarangayName: (request.punongBarangayName ?? '').trim(),
        treasurerName: (request.treasurerName ?? '').trim(),
      };
      return settingsInfo();
    case 'save_numbering':
      guardFor('administrator', true);
      checkPattern('RCD', request.rcdPattern ?? '', request.rcdSerialDigits ?? '');
      checkPattern('DV', request.dvPattern ?? '', request.dvSerialDigits ?? '');
      rcd = { pattern: request.rcdPattern, digits: request.rcdSerialDigits };
      dv = { pattern: request.dvPattern, digits: request.dvSerialDigits };
      return settingsInfo();
    case 'save_display':
      guardFor('administrator', true);
      if (!['normal', 'larger'].includes(request.textSize ?? '')) {
        throw refuse('failed', 'The text size is not valid. Nothing was changed.');
      }
      textSize = request.textSize;
      return settingsInfo();
    case 'get_security_settings':
      guardFor('administrator', false);
      return securityInfo();
    case 'save_security_settings': {
      guardFor('administrator', true);
      const minutes = request.autoLockMinutes ?? '';
      if (!/^\d+$/.test(minutes) || Number(minutes) < 1 || Number(minutes) > 60) {
        throw refuse(
          'failed',
          'The auto-lock time is not valid: use 1 to 60 minutes. Nothing was changed.',
        );
      }
      savedAutoLock = Number(minutes);
      return securityInfo();
    }
    case 'list_fiscal_years':
      guardFor('treasurer', false);
      return fiscalYearsInfo();
    case 'create_fiscal_year': {
      guardFor('treasurer', true);
      const year = (args?.request as { year?: number } | undefined)?.year ?? 0;
      if (year < 2000 || year > LAST_YEAR) {
        throw refuse('failed', `The fiscal year must be between 2000 and ${LAST_YEAR}.`);
      }
      if (fiscalYears.some((existing) => existing.year === year)) {
        throw refuse('failed', `Fiscal year ${year} already exists. Nothing was changed.`);
      }
      addFiscalYear(year);
      return fiscalYearsInfo();
    }
    default:
      throw refuse('failed', 'Something went wrong. Nothing was changed.');
  }
}

mockIPC((command, args) => handle(command, args as Args));

window.__btdMock = {
  calls,
  expireSession() {
    if (signedIn) ended = true;
  },
  failDashboard(message) {
    dashboardFailure = message;
  },
  notifyDataChanged,
  marker: TEST_ONLY_MARKER,
};
