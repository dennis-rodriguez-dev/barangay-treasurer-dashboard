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
  MenuEntry,
  SessionInfo,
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
  const menu: MenuEntry[] = [{ key: 'dashboard', label: 'Dashboard' }];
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
    autoLockMinutes: config.autoLockMinutes ?? 10,
    barangayName: config.barangayName === undefined ? null : config.barangayName,
    menu,
    textSize: 'normal',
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
