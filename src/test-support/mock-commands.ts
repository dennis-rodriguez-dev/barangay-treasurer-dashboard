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
  AccountInfo,
  AccountsInfo,
  AuditEntryInfo,
  AuditLogInfo,
  BackupInfo,
  BankAccountInfo,
  BankAccountsInfo,
  BookletsInfo,
  CommandError,
  CommandErrorKind,
  DashboardInfo,
  BankCreditDetailInfo,
  BankCreditFormInfo,
  BankCreditPreviewInfo,
  BankCreditRequest,
  BudgetDetailInfo,
  BudgetEntryInfo,
  BudgetFormInfo,
  BudgetInfo,
  BudgetItemInfo,
  BudgetTotalsInfo,
  SaobAmountsInfo,
  SaobInfo,
  SaobPartInfo,
  SaveBudgetItemRequest,
  CashbookInfo,
  CashbookRequest,
  ClosePreviewInfo,
  MonthInfo,
  MonthsInfo,
  DepositDetailInfo,
  DepositFormInfo,
  DepositItemInfo,
  DepositPreviewInfo,
  DepositRequest,
  DepositsInfo,
  FiscalYearInfo,
  FiscalYearsInfo,
  FundInfo,
  FundsInfo,
  MenuEntry,
  NumberPatternInfo,
  OpeningBalancesInfo,
  OpeningBalancesRequest,
  OpeningPreviewInfo,
  RcdDetailInfo,
  RcdInfo,
  RcdPreviewInfo,
  RcdQuantityInfo,
  RcdReportInfo,
  RcdsInfo,
  ReceiptFormInfo,
  ReceiptInfo,
  ReceiptPreviewInfo,
  ReceiptRequest,
  ReceiptsInfo,
  SecuritySettingsInfo,
  SessionInfo,
  CheckInfo,
  CheckRegisterInfo,
  ListChecksRequest,
  SupplierInfo,
  SuppliersInfo,
  VoucherDetailInfo,
  VoucherFormInfo,
  VoucherInfo,
  VoucherPreviewInfo,
  VoucherRequest,
  VouchersInfo,
  SettingsInfo,
  UserChangeResult,
  UsersInfo,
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
  /** `false` once deactivated. */
  active?: boolean;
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
  /** Loads the standard funds before the page opens. */
  fundTemplateLoaded?: boolean;
  /** Codes of funds that other records use, so their code is fixed. */
  usedFunds?: string[];
  /** Loads the standard account list before the page opens. */
  accountSeedLoaded?: boolean;
  /** Codes of accounts that other records use, so their code and class are fixed. */
  usedAccounts?: string[];
  /** Synthetic audit entries (60 by default), one per minute on 18 December 2026. */
  auditEntries?: number;
  /** A fiscal year, funds, accounts and the booklet 0000051 to 0000200. */
  collectionsReady?: boolean;
  /** Synthetic receipts already recorded from that booklet. */
  receipts?: number;
  /** With `collectionsReady`: a bank account, and opening balances with ₱1,000.00 on hand. */
  depositsReady?: boolean;
  /** The month the opening balances start in, December (12) by default. */
  startMonth?: number;
  /** With `depositsReady`: bank credits of ₱100.00 already posted, on 10 December. */
  bankCredits?: number;
  /** With `depositsReady`: months already closed, from the start month. */
  monthsClosed?: number;
  /** With `collectionsReady`: posts an annual budget for 2026 with this many items of ₱100.00. */
  budgetItems?: number;
  /** With `depositsReady` and `budgetItems`: vouchers of ₱1.00 already posted, on 10 December. */
  vouchers?: number;
  /** Synthetic suppliers already in the directory. */
  suppliers?: number;
  /** Posts an RCD of the receipts recorded, before the page opens. The first is by check. */
  rcdPosted?: boolean;
  /** The Treasurer's name under Settings. Blank by default, which blocks posting an RCD. */
  treasurerName?: string;
  /** The Punong Barangay in Settings, Signatories. */
  punongBarangayName?: string;
  /** The folder window is closed without choosing a folder. */
  backupPickCancelled?: boolean;
  /** With `databaseHealth: 'error'`: the database is missing or cannot be unlocked. */
  restoreOffered?: boolean;
  /** A new installation: no account exists, so the setup wizard runs. */
  setupNeeded?: boolean;
}

interface MockControl {
  /** Every command the UI called, in order. */
  calls: string[];
  /** Ends the session as the auto-lock would. */
  expireSession(): void;
  /** Makes the next `get_dashboard` calls fail with this message, or succeed again with null. */
  failDashboard(message: string | null): void;
  /** Makes the next call of one command fail with this message, once. */
  failNext(command: string, message: string): void;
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
// A new installation has no account until the setup wizard runs (M1-14).
if (config.setupNeeded) users.length = 0;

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
let signatories = {
  punongBarangayName: config.punongBarangayName ?? '',
  treasurerName: config.treasurerName ?? '',
};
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

function restoreOffered(): boolean {
  if (config.databaseHealth === 'error') return config.restoreOffered ?? false;
  return !users.some((user) => user.role === 'administrator');
}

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
    schemaVersion: error ? null : 6,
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
    setupNeeded: !error && !users.some((user) => user.role === 'administrator'),
    restoreOffered: restoreOffered(),
  };
}

function sessionInfo(user: MockUser): SessionInfo {
  // The same order and roles as `menu_for` in Rust (crates/core/src/navigation.rs).
  const menu: MenuEntry[] = [{ key: 'dashboard', label: 'Dashboard' }];
  if (user.role === 'treasurer') {
    menu.push({ key: 'collections', label: 'Collections' });
    menu.push({ key: 'deposits', label: 'Deposits' });
    menu.push({ key: 'cashbook', label: 'Cashbook' });
    menu.push({ key: 'budget', label: 'Budget' });
    menu.push({ key: 'disbursements', label: 'Disbursements' });
    menu.push({ key: 'suppliers', label: 'Suppliers' });
    menu.push({ key: 'fiscal-years', label: 'Fiscal years' });
    menu.push({ key: 'funds', label: 'Funds' });
    menu.push({ key: 'chart-of-accounts', label: 'Chart of accounts' });
  }
  if (user.role === 'administrator') {
    menu.push({ key: 'cashbook', label: 'Cashbook' });
    menu.push({ key: 'budget', label: 'Budget' });
    menu.push({ key: 'disbursements', label: 'Disbursements' });
    menu.push({ key: 'users', label: 'Users' });
  }
  if (user.role === 'administrator' || user.role === 'treasurer') {
    menu.push({ key: 'audit-log', label: 'Audit log' });
  }
  menu.push({ key: 'backup', label: 'Backup' });
  if (user.role === 'administrator') {
    menu.push({ key: 'settings', label: 'Settings' });
  }
  menu.push({ key: 'about', label: 'About' });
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
    permissions:
      user.role === 'administrator' ? ['dashboard.view', 'backup.restore'] : ['dashboard.view'],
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

// Backups (M4-02). The real rules are tested in Rust (crates/storage/tests/backup.rs).
let lastBackup = 'Never';
let backupFolder: string | null = null;
const MIN_BACKUP_PASSWORD_CHARS = 12;

function backupInfo(): BackupInfo {
  return { lastBackup, folder: backupFolder, minPasswordChars: MIN_BACKUP_PASSWORD_CHARS };
}

// Restoring (M4-05, M4-06). The real rules are tested in crates/storage/tests/restore.rs.
const RESTORE_FILE = 'E:\\Backups\\BarangayTreasurer-backup-2026-12-17-090000.btdbak';
const KEPT_FOLDER = 'C:\\Users\\Synthetic\\AppData\\Local\\ph.dennisrodriguez\\safety-copies';
let restoreFile: string | null = null;
let restoreChecked = false;

function restoreGuard(signedInCommand: boolean): void {
  if (!signedInCommand) {
    if (!restoreOffered()) throw refuse('failed', 'Log in as an Administrator to restore.');
  } else if (guard(false).role !== 'administrator') {
    throw refuse('permissionDenied', 'Your role does not allow this.');
  }
}

function dashboardInfo(): DashboardInfo {
  return {
    today: '2026-12-18',
    todayLabel: 'Friday, 18 December 2026',
    lastBackup,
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

for (const year of config.fiscalYears ?? (config.collectionsReady ? [2026] : [])) {
  addFiscalYear(year);
}

// Funds (M1-11). The real rules are tested in Rust (crates/storage/tests/funds.rs and
// master_data_commands.rs); this only mimics the replies.
const FUND_TEMPLATE: [string, string, number, string, string, string][] = [
  ['GF', 'General Fund', 0, '', '', ''],
  ['DF', '20% Development Fund', 2000, 'Annual NTA', 'Minimum ("no less than")', 'LGC s. 287'],
  ['SK', 'Sangguniang Kabataan', 1000, 'General funds of the barangay', 'Fixed', 'LGC s. 329'],
  [
    'BDRRMF',
    'Barangay DRRM Fund',
    500,
    'Estimated revenue from regular sources',
    'Minimum',
    'RA 10121',
  ],
  ['GAD', 'Gender and Development', 500, "LGU's total budget appropriations", 'Minimum', 'RA 7192'],
  ['SCPWD', 'Senior Citizens and PWD', 0, 'None set', 'No percentage in the manual', 'RA 7432'],
  [
    'BCPC',
    'Barangay Council for the Protection of Children',
    100,
    'NTA of the barangay',
    'Required',
    'RA 9344',
  ],
];
const funds: FundInfo[] = [];
let nextFundId = 1;

function percentText(basisPoints: number): string {
  return `${Math.floor(basisPoints / 100)}.${String(basisPoints % 100).padStart(2, '0')}`;
}

function parsePercent(text: string): number {
  const match = /^\s*(\d{0,3})(?:\.(\d{0,2}))?\s*%?\s*$/.exec(text);
  const basisPoints = match
    ? Number(match[1] || 0) * 100 + Number((match[2] ?? '').padEnd(2, '0'))
    : NaN;
  if (!match || (!match[1] && !match[2]) || basisPoints > 10000) {
    throw refuse(
      'failed',
      'The set-aside percentage is not valid: use a number from 0 to 100 with at most two decimals. Nothing was changed.',
    );
  }
  return basisPoints;
}

function addFund(code: string, name: string, basisPoints: number): void {
  const template = FUND_TEMPLATE.find(([templateCode]) => templateCode === code);
  funds.push({
    id: nextFundId++,
    code,
    name,
    setAside: `${percentText(basisPoints)}%`,
    setAsideInput: percentText(basisPoints),
    calculationBase: template?.[3] ?? '',
    kind: template?.[4] ?? '',
    legalReference: template?.[5] ?? '',
    active: true,
    status: 'Active',
    used: (config.usedFunds ?? []).includes(code),
  });
}

function fundsInfo(): FundsInfo {
  return {
    funds: [...funds],
    templateMissing: FUND_TEMPLATE.filter(([code]) => !funds.some((f) => f.code === code)).length,
  };
}

function loadTemplate(): number {
  let added = 0;
  for (const [code, name, basisPoints] of FUND_TEMPLATE) {
    if (!funds.some((fund) => fund.code === code)) {
      addFund(code, name, basisPoints);
      added += 1;
    }
  }
  return added;
}

if (config.fundTemplateLoaded || config.collectionsReady) {
  loadTemplate();
}

function checkFund(
  request: Request,
  except?: number,
): { code: string; name: string; basisPoints: number } {
  const code = (request.code ?? '').trim().toUpperCase();
  if (!/^[A-Z0-9-]{1,12}$/.test(code)) {
    throw refuse(
      'failed',
      'The fund code is not valid: use only letters, digits and -. Nothing was changed.',
    );
  }
  const name = (request.name ?? '').trim();
  if (!name) {
    throw refuse('failed', 'The fund name is not valid: it is required. Nothing was changed.');
  }
  const basisPoints = parsePercent(request.setAside ?? '');
  if (funds.some((fund) => fund.code === code && fund.id !== except)) {
    throw refuse('failed', `The fund code ${code} is already used. Nothing was changed.`);
  }
  return { code, name, basisPoints };
}

// Chart of accounts (M1-12). The real rules are tested in Rust (crates/storage/tests/accounts.rs
// and master_data_commands.rs); this only mimics the replies with a short synthetic list.
const ACCOUNT_SEED: [string, string, string][] = [
  ['4-01-010', 'income', 'Share from Real Property Tax'],
  ['4-02-010', 'income', 'Barangay Clearance Fees'],
  ['4-04-010', 'income', 'Share from National Tax Allotment'],
  ['5-02-030', 'expense', 'Office Supplies Expenses'],
  ['5-02-070', 'expense', 'Electricity Expenses'],
  ['5-03-010', 'expense', 'Bank Charges'],
  ['5-04-020', 'expense', 'Machinery and Equipment'],
];
const CLASS_LABELS: Record<string, string> = { income: 'Income', expense: 'Expense' };
const accounts: AccountInfo[] = [];
let nextAccountId = 1;

function addAccount(code: string, accountClass: string, title: string): void {
  accounts.push({
    id: nextAccountId++,
    code,
    title,
    accountClass,
    classLabel: CLASS_LABELS[accountClass] ?? accountClass,
    active: true,
    status: 'Active',
    used: (config.usedAccounts ?? []).includes(code),
  });
}

function loadSeed(): number {
  let added = 0;
  for (const [code, accountClass, title] of ACCOUNT_SEED) {
    if (!accounts.some((account) => account.code === code)) {
      addAccount(code, accountClass, title);
      added += 1;
    }
  }
  return added;
}

if (config.accountSeedLoaded || config.collectionsReady) {
  loadSeed();
}

function accountsInfo(query: string): AccountsInfo {
  const needle = query.trim().toLowerCase();
  return {
    accounts: accounts
      .filter((a) => `${a.code} ${a.title}`.toLowerCase().includes(needle))
      .sort((a, b) => (a.code < b.code ? -1 : 1)),
    total: accounts.length,
    seedMissing: ACCOUNT_SEED.filter(([code]) => !accounts.some((a) => a.code === code)).length,
    classes: [
      { key: 'income', label: 'Income' },
      { key: 'expense', label: 'Expense' },
    ],
  };
}

function checkAccount(
  request: Request,
  except?: number,
): { code: string; title: string; accountClass: string } {
  const code = (request.code ?? '').trim().toUpperCase();
  if (!/^[A-Z0-9][A-Z0-9.-]{0,19}$/.test(code)) {
    throw refuse(
      'failed',
      'The account code is not valid: use only letters, digits, - and .. Nothing was changed.',
    );
  }
  const title = (request.title ?? '').trim();
  if (!title) {
    throw refuse('failed', 'The account title is not valid: it is required. Nothing was changed.');
  }
  const accountClass = request.accountClass ?? '';
  if (!CLASS_LABELS[accountClass]) {
    throw refuse(
      'failed',
      'The account class is not valid: choose income or expense. Nothing was changed.',
    );
  }
  if (accounts.some((a) => a.code === code && a.id !== except)) {
    throw refuse('failed', `The account code ${code} is already used. Nothing was changed.`);
  }
  return { code, title, accountClass };
}

// Suppliers (M6-02). The real rules are tested in Rust (crates/storage/tests/suppliers.rs).
const suppliers: SupplierInfo[] = [];

for (let id = 1; id <= (config.suppliers ?? 0); id += 1) {
  const name = `Synthetic Supplier ${String(id).padStart(2, '0')}`;
  const details = { address: 'Synthetic Street', tin: '111-222-333', contactNumber: '' };
  suppliers.push({ id, name, ...details, active: true, status: 'Active' });
}

function suppliersInfo(query: string): SuppliersInfo {
  const needle = query.trim().toLowerCase();
  return {
    suppliers: suppliers
      .filter((s) => `${s.name}\n${s.tin}`.toLowerCase().includes(needle))
      .sort((a, b) => Number(b.active) - Number(a.active) || a.name.localeCompare(b.name)),
    total: suppliers.length,
  };
}

function saveSupplier(request: Request, id: number | null): null {
  const name = (request.name ?? '').trim();
  if (!name) {
    throw refuse('failed', 'The supplier name is not valid: it is required. Nothing was changed.');
  }
  if (suppliers.some((s) => s.id !== id && s.name.toLowerCase() === name.toLowerCase())) {
    throw refuse(
      'failed',
      'A supplier with this name is already in the directory. Nothing was changed.',
    );
  }
  const { address = '', tin = '', contactNumber = '' } = request;
  const details = { name, address, tin, contactNumber };
  const existing = suppliers.find((s) => s.id === id);
  if (existing) {
    Object.assign(existing, details);
  } else {
    suppliers.push({ id: suppliers.length + 1, ...details, active: true, status: 'Active' });
  }
  return null;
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

// Collections (M2). The real rules are tested in Rust (crates/storage/tests/receipts.rs and
// collections_commands.rs); this only mimics the replies the screens show.
const MOCK_TODAY = '2026-12-18';
interface MockBooklet {
  id: number;
  series: string;
  first: number;
  last: number;
  start: number;
  width: number;
  receivedOn: string;
}
interface MockReceipt {
  id: number;
  form: ReceiptRequest;
  number: number;
  centavos: number;
  status: 'Posted' | 'Cancelled' | 'Replaced';
  reason: string;
}
const booklets: MockBooklet[] = [];
const receipts: MockReceipt[] = [];

function digits(booklet: MockBooklet, number: number): string {
  return String(number).padStart(booklet.width, '0');
}

function printed(booklet: MockBooklet, number: number): string {
  return digits(booklet, number) + (booklet.series ? ` ${booklet.series}` : '');
}

function rangeText(booklet: MockBooklet, first: number, last: number): string {
  const from = printed(booklet, first);
  return first === last ? from : `${from} to ${printed(booklet, last)}`;
}

/** The numbers in effect, the next one and the skipped ones (one run is enough here). */
function numbersOf(booklet: MockBooklet) {
  const used = receipts
    .filter((r) => r.form.bookletId === booklet.id && r.status !== 'Replaced')
    .map((r) => r.number);
  const highest = Math.max(booklet.start - 1, ...used);
  const missing: number[] = [];
  for (let n = booklet.start; n < highest; n++) if (!used.includes(n)) missing.push(n);
  return {
    used,
    next: highest < booklet.last ? highest + 1 : null,
    missing: missing.length ? rangeText(booklet, missing[0]!, missing[missing.length - 1]!) : '',
    remaining: booklet.last - booklet.start + 1 - used.length,
  };
}

function pesos(centavos: number): string {
  const whole = String(Math.floor(centavos / 100)).replace(/\B(?=(\d{3})+$)/g, ',');
  return `₱${whole}.${String(centavos % 100).padStart(2, '0')}`;
}

function bookletById(id: number): MockBooklet {
  const booklet = booklets.find((b) => b.id === id);
  if (!booklet) throw refuse('failed', 'The booklet was not found. Nothing was changed.');
  return booklet;
}

function bookletsInfo(): BookletsInfo {
  return {
    today: MOCK_TODAY,
    booklets: booklets.map((b) => {
      const n = numbersOf(b);
      const used = receipts.some((r) => r.form.bookletId === b.id);
      return {
        id: b.id,
        range: rangeText(b, b.first, b.last),
        nextNumber: n.next === null ? '' : printed(b, n.next),
        missing: n.missing,
        remaining: String(n.remaining),
        receivedOn: b.receivedOn,
        used,
        status: n.remaining === 0 ? 'Finished' : used ? 'In use' : 'Unused',
        series: b.series,
        first: digits(b, b.first),
        last: digits(b, b.last),
        start: digits(b, b.start),
      };
    }),
  };
}

function saveBooklet(request: Request, id: number | null): BookletsInfo {
  const { first = '', last = '', next = '', series = '', receivedOn = '' } = request;
  if (!/^\d{1,9}$/.test(first) || !/^\d{1,9}$/.test(last) || Number(last) < Number(first)) {
    throw refuse('failed', 'The last number must not be before the first. Nothing was changed.');
  }
  const booklet: MockBooklet = {
    id: id ?? booklets.length + 1,
    series: series.trim().toUpperCase(),
    first: Number(first),
    last: Number(last),
    start: Number(next || first),
    width: first.length,
    receivedOn,
  };
  const overlap = booklets.find(
    (b) =>
      b.id !== id &&
      b.series === booklet.series &&
      b.first <= booklet.last &&
      booklet.first <= b.last,
  );
  if (overlap) {
    throw refuse(
      'failed',
      `These numbers overlap the booklet ${rangeText(overlap, overlap.first, overlap.last)}. Nothing was changed.`,
    );
  }
  if (id === null) booklets.push(booklet);
  else Object.assign(bookletById(id), booklet);
  return bookletsInfo();
}

function receiptForm(): ReceiptFormInfo {
  const open = booklets.filter((b) => numbersOf(b).remaining > 0);
  return {
    today: MOCK_TODAY,
    booklets: open.map((b) => {
      const n = numbersOf(b);
      const range = rangeText(b, b.first, b.last);
      return {
        id: b.id,
        label: n.missing ? `${range} (missing ${n.missing})` : range,
        next: n.next === null ? '' : digits(b, n.next),
      };
    }),
    accounts: accounts
      .filter((a) => a.active && a.accountClass === 'income')
      .map((a) => ({ id: a.id, label: `${a.code} ${a.title}` })),
    funds: funds.filter((f) => f.active).map((f) => ({ id: f.id, label: `${f.code} ${f.name}` })),
    defaultFundId: funds[0]?.id ?? null,
    maxLines: 10,
    notReady: open.length
      ? ''
      : 'Register an official receipt booklet first, on the OR booklets tab.',
  };
}

function checkNumber(booklet: MockBooklet, text: string, except: number | null) {
  const number = Number(text);
  if (!/^\d+$/.test(text) || number < booklet.start || number > booklet.last) {
    throw refuse(
      'failed',
      `Receipt ${text} is not in this booklet, which has ${rangeText(booklet, booklet.start, booklet.last)}. Nothing was changed.`,
    );
  }
  const own = receipts.find((r) => r.id === except)?.number;
  const { used, next } = numbersOf(booklet);
  if (number !== own && used.includes(number)) {
    throw refuse(
      'failed',
      `Receipt ${printed(booklet, number)} is already recorded. Nothing was changed.`,
    );
  }
  const skipped = next !== null && number > next ? rangeText(booklet, next, number - 1) : '';
  return { number, skipped };
}

function checkReceipt(form: ReceiptRequest, except: number | null) {
  const booklet = bookletById(form.bookletId);
  return { booklet, ...checkNumber(booklet, form.number, except), ...contentsOf(form) };
}

function contentsOf(form: ReceiptRequest) {
  if (!form.payor.trim()) {
    throw refuse('failed', 'The payor is not valid: it is required. Nothing was changed.');
  }
  const payment =
    form.paymentMode === 'check'
      ? `Check ${form.checkNumber}, ${form.checkBank}, ${form.checkDate}`
      : 'Cash';
  return { ...linesOf(form.lines), payment };
}

function linesOf(typed: ReceiptRequest['lines']) {
  let centavos = 0;
  const lines = typed.map((line) => {
    const account = accounts.find((a) => a.id === line.accountId);
    const fund = funds.find((f) => f.id === line.fundId);
    if (!account || !fund) {
      throw refuse('failed', 'Line 1: choose an active income account. Nothing was changed.');
    }
    const match = /^(\d[\d,]*)(?:\.(\d{1,2}))?$/.exec(line.amount);
    const amount = match
      ? Number(match[1]!.replaceAll(',', '')) * 100 + Number((match[2] ?? '').padEnd(2, '0'))
      : 0;
    if (amount === 0) {
      throw refuse('failed', 'The amount is not valid: it must be above zero.');
    }
    centavos += amount;
    return {
      label: `${account.code} ${account.title} (${fund.code})`,
      account: `${account.code} ${account.title}`,
      fund: fund.code,
      amount: pesos(amount),
    };
  });
  return { centavos, lines };
}

function previewOf(form: ReceiptRequest, replaces: number | null): ReceiptPreviewInfo {
  const ok = checkReceipt(form, replaces);
  return {
    number: printed(ok.booklet, ok.number),
    date: form.date,
    payor: form.payor.trim(),
    payment: ok.payment,
    lines: ok.lines.map(({ label, amount }) => ({ label, amount })),
    total: pesos(ok.centavos),
    skipped: ok.skipped,
  };
}

function addReceipt(form: ReceiptRequest, replaces: number | null, allowSkipped: boolean): void {
  const { number, skipped, centavos } = checkReceipt(form, replaces);
  if (skipped && !allowSkipped) {
    throw refuse(
      'failed',
      `This skips ${skipped}, which are not recorded yet. Nothing was changed.`,
    );
  }
  receipts.push({ id: receipts.length + 1, form, number, centavos, status: 'Posted', reason: '' });
}

/** Ends a posted entry, which needs a reason. */
function endReceipt(id: number, reason: string, status: 'Cancelled' | 'Replaced'): void {
  const receipt = receipts.find((r) => r.id === id && r.status === 'Posted');
  if (!receipt) throw refuse('failed', 'The receipt was not found. Nothing was changed.');
  if (!reason.trim()) {
    throw refuse('failed', 'The reason is not valid: it is required. Nothing was changed.');
  }
  receipt.status = status;
  receipt.reason = reason.trim();
}

function receiptInfo(receipt: MockReceipt): ReceiptInfo {
  const { form, status } = receipt;
  const booklet = bookletById(form.bookletId);
  const ok = form.lines.length === 0 ? null : contentsOf(form);
  return {
    id: receipt.id,
    number: printed(booklet, receipt.number),
    date: form.date,
    payor: form.payor,
    payment: ok?.payment ?? '',
    total: pesos(status === 'Posted' ? receipt.centavos : 0),
    status,
    reason: receipt.reason,
    rcd: reportedIn(receipt)?.number ?? '',
    canChange: status === 'Posted' && !reportedIn(receipt),
    lines: (ok?.lines ?? []).map(({ account, fund, amount }) => ({ account, fund, amount })),
    form,
  };
}

function receiptsInfo(query: string, from: string, to: string, page: number): ReceiptsInfo {
  const needle = query.trim().toLowerCase();
  const matching = receipts
    .filter(
      (r) =>
        `${printed(bookletById(r.form.bookletId), r.number)} ${r.form.payor}`
          .toLowerCase()
          .includes(needle) &&
        (!from || r.form.date >= from) &&
        (!to || r.form.date <= to),
    )
    .sort((a, b) => b.number - a.number || b.id - a.id);
  const pages = Math.max(1, Math.ceil(matching.length / 50));
  const shown = Math.min(Math.max(page, 1), pages);
  return {
    receipts: matching.slice((shown - 1) * 50, shown * 50).map(receiptInfo),
    page: shown,
    pages,
    total: matching.length,
  };
}

// The RCD (M2-05). The real rules are tested in Rust (crates/storage/tests/rcds.rs).
interface MockRcd {
  id: number;
  number: string;
  from: string;
  to: string;
  receiptIds: number[];
  report: RcdReportInfo;
  reason: string | null;
}
const rcds: MockRcd[] = [];

function reportedIn(receipt: MockReceipt): MockRcd | undefined {
  return rcds.find((rcd) => rcd.reason === null && rcd.receiptIds.includes(receipt.id));
}

function unreported(to: string): MockReceipt[] {
  return receipts.filter(
    (r) => r.status !== 'Replaced' && !reportedIn(r) && (!to || r.form.date <= to),
  );
}

function oldestUnreported(): string {
  return unreported('')
    .map((r) => r.form.date)
    .sort()[0]!;
}

function prepareRcd(to: string): { list: MockReceipt[]; preview: RcdPreviewInfo } {
  const list = unreported(to);
  if (list.length === 0 || to > MOCK_TODAY) {
    throw refuse(
      'failed',
      'The "up to" date is not valid: no unreported receipt is dated on or before it. Nothing was changed.',
    );
  }
  let cash = 0;
  let check = 0;
  const fundTotals = new Map<number, number>();
  const accountTotals = new Map<number, number>();
  const add = (map: Map<number, number>, id: number, amount: number) =>
    map.set(id, (map.get(id) ?? 0) + amount);
  for (const receipt of list.filter((r) => r.status === 'Posted')) {
    if (receipt.form.paymentMode === 'check') check += receipt.centavos;
    else cash += receipt.centavos;
    for (const line of receipt.form.lines) {
      const amount = Math.round(Number(line.amount.replaceAll(',', '')) * 100);
      add(fundTotals, line.fundId, amount);
      add(accountTotals, line.accountId, amount);
    }
  }
  const quantity = (booklet: MockBooklet, from: number, last: number): RcdQuantityInfo =>
    from > last
      ? { quantity: '', numbers: '' }
      : { quantity: String(last - from + 1), numbers: rangeText(booklet, from, last) };
  const blocked = booklets
    .filter((b) => numbersOf(b).missing)
    .map(
      (b) =>
        `These receipt numbers have no record: ${numbersOf(b).missing}. Record or cancel them first`,
    );
  if (!signatories.treasurerName) {
    blocked.push(
      "The Treasurer's name is blank. Ask the Administrator to add it under Settings, Signatories",
    );
  }
  const from = oldestUnreported();
  return {
    list,
    preview: {
      blocked,
      report: {
        period: from === to ? from : `${from} to ${to}`,
        barangayName: profile?.barangayName ?? '',
        municipality: profile?.municipality ?? '',
        province: profile?.province ?? '',
        treasurerName: signatories.treasurerName,
        receipts: list.map((receipt) => {
          const shown = receiptInfo(receipt);
          return {
            id: receipt.id,
            date: shown.date,
            number: shown.number,
            payor: shown.payor,
            nature:
              receipt.status === 'Posted'
                ? shown.lines
                    .map((line) => `${line.account.replace(/^\S+ /, '')} (${line.fund})`)
                    .join('; ')
                : 'Cancelled',
            payment: shown.payment,
            amount: shown.total,
          };
        }),
        cash: pesos(cash),
        check: pesos(check),
        total: pesos(cash + check),
        funds: [...fundTotals].map(([id, amount]) => {
          const fund = funds.find((f) => f.id === id)!;
          return { code: fund.code, name: fund.name, amount: pesos(amount) };
        }),
        accounts: [...accountTotals].map(([id, amount]) => {
          const account = accounts.find((a) => a.id === id)!;
          return { code: account.code, name: account.title, amount: pesos(amount) };
        }),
        booklets: booklets.map((b) => {
          const numbers = list.filter((r) => r.form.bookletId === b.id).map((r) => r.number);
          const first = Math.min(...numbers, b.last + 1);
          const last = Math.max(...numbers, first - 1);
          return {
            id: b.id,
            beginning: quantity(b, first, b.last),
            received: { quantity: '', numbers: '' },
            issued: quantity(b, first, last),
            ending: quantity(b, last + 1, b.last),
          };
        }),
      },
    },
  };
}

function rcdInfo(rcd: MockRcd): RcdInfo {
  return {
    id: rcd.id,
    number: rcd.number,
    from: rcd.from,
    to: rcd.to,
    receipts: String(rcd.receiptIds.length),
    total: rcd.report.total,
    status: rcd.reason === null ? 'Posted' : 'Cancelled',
    reason: rcd.reason ?? '',
    canCancel: rcd === rcds.filter((r) => r.reason === null).at(-1) && depositsOf(rcd).length === 0,
  };
}

function rcdsInfo(): RcdsInfo {
  return { rcds: rcds.map(rcdInfo).reverse(), page: 1, pages: 1, total: rcds.length };
}

function postRcd(to: string): RcdDetailInfo {
  const { list, preview } = prepareRcd(to);
  if (preview.blocked.length) {
    throw refuse('failed', `The RCD cannot be posted yet. ${preview.blocked[0]}.`);
  }
  const rcd: MockRcd = {
    id: rcds.length + 1,
    number: `2026-12-${String(rcds.length + 1).padStart(4, '0')}`,
    from: oldestUnreported(),
    to,
    receiptIds: list.map((r) => r.id),
    report: preview.report,
    reason: null,
  };
  rcds.push(rcd);
  return rcdDetail(rcd);
}

function rcdDetail(rcd: MockRcd): RcdDetailInfo {
  return {
    rcd: rcdInfo(rcd),
    report: rcd.report,
    deposits: depositsOf(rcd).map((deposit) => ({
      id: deposit.id,
      account: accountLabel(deposit.request.bankAccountId),
      reference: deposit.request.reference,
      date: deposit.request.date,
      amount: pesos(
        deposit.items
          .filter((item) => item.key.startsWith(`rcd-${rcd.id}-`))
          .reduce((sum, item) => sum + centavosOf(item.amount), 0),
      ),
    })),
    printedOn: 'December 18, 2026',
  };
}

// Deposits (M3). The real rules are tested in Rust (crates/storage/tests/deposits.rs and
// deposits_commands.rs); this only mimics the replies the screens show.
interface MockDeposit {
  id: number;
  request: DepositRequest;
  items: DepositItemInfo[];
  reason: string;
}
const bankAccounts: BankAccountInfo[] = [];
const deposits: MockDeposit[] = [];
interface MockCredit {
  request: BankCreditRequest;
  reason: string;
}
const credits: MockCredit[] = [];
interface MockVoucher {
  id: number;
  request: VoucherRequest;
  reason: string;
  /** The first one first. Only the last one can be issued. */
  checks: { number: string; reason: string }[];
}
const vouchers: MockVoucher[] = [];
let opening: OpeningBalancesRequest | null = null;

function monthStart(month: number): string {
  return `2026-${String(month).padStart(2, '0')}-01`;
}

function centavosOf(text: string): number {
  const match = /^₱?(\d[\d,]*)(?:\.(\d{1,2}))?$/.exec(text);
  if (!match) {
    throw refuse('failed', 'This is not a valid peso amount: enter an amount.');
  }
  return Number(match[1]!.replaceAll(',', '')) * 100 + Number((match[2] ?? '').padEnd(2, '0'));
}

function posted(): MockDeposit[] {
  return deposits.filter((deposit) => !deposit.reason);
}

function depositsOf(rcd: MockRcd): MockDeposit[] {
  return posted().filter((d) => d.items.some((item) => item.key.startsWith(`rcd-${rcd.id}-`)));
}

function accountLabel(id: number): string {
  const account = bankAccounts.find((a) => a.id === id);
  if (!account) throw refuse('failed', 'The bank account was not found. Nothing was changed.');
  return `${account.bankName} ${account.accountNumber}`;
}

function bankAccountsInfo(): BankAccountsInfo {
  return {
    accounts: bankAccounts
      .map((account) => ({
        ...account,
        status: account.active ? 'Active' : 'Inactive',
        used:
          deposits.some((deposit) => deposit.request.bankAccountId === account.id) ||
          credits.some((credit) => credit.request.bankAccountId === account.id) ||
          vouchers.some((voucher) => voucher.request.bankAccountId === account.id) ||
          (opening?.accounts ?? []).some((a) => a.id === account.id && centavosOf(a.amount) > 0),
      }))
      .sort((a, b) => Number(b.active) - Number(a.active)),
  };
}

function saveBankAccount(request: Request, id: number | null): BankAccountsInfo {
  const { bankName = '', branch = '', accountName = '', accountNumber = '' } = request;
  if (!bankName.trim()) {
    throw refuse('failed', 'The bank is not valid: it is required. Nothing was changed.');
  }
  const details = { bankName: bankName.trim(), branch, accountName, accountNumber };
  if (bankAccounts.some((a) => a.id !== id && a.accountNumber === accountNumber)) {
    throw refuse(
      'failed',
      'This bank already has an account with this number. Nothing was changed.',
    );
  }
  const existing = bankAccounts.find((account) => account.id === id);
  if (existing) Object.assign(existing, details);
  else {
    bankAccounts.push({
      id: bankAccounts.length + 1,
      ...details,
      active: true,
      status: 'Active',
      used: false,
    });
  }
  return bankAccountsInfo();
}

function openingInfo(): OpeningBalancesInfo {
  const start = opening?.startMonthId ?? 0;
  const locked = posted().some((d) => d.items.some((item) => item.key.startsWith('opening-')));
  const months = fiscalYears.length
    ? MONTHS.map((name, index) => ({ id: index + 1, label: `${name} 2026` }))
    : [];
  return {
    saved: opening !== null,
    notReady: months.length
      ? ''
      : 'Add the fiscal year of your oldest records first, on the Fiscal years page.',
    locked: locked ? 'a deposit uses the money on hand. Cancel that deposit first' : '',
    months,
    startMonthId: start,
    startMonth: months[start - 1]?.label ?? '',
    lines: opening?.lines ?? [],
    accounts: bankAccounts.map((account) => ({
      id: account.id,
      amount: opening?.accounts.find((a) => a.id === account.id)?.amount ?? '0.00',
    })),
    accountLabels: bankAccounts.map(({ id }) => ({ id, label: accountLabel(id) })),
    maxLines: 50,
  };
}

function previewOpening(request: OpeningBalancesRequest): OpeningPreviewInfo {
  if (!request.startMonthId) {
    throw refuse(
      'failed',
      'The start month cannot be used: choose an open month that has begun. Nothing was changed.',
    );
  }
  const sum = (form: string) =>
    pesos(
      request.lines
        .filter((line) => line.form === form)
        .reduce((total, line) => total + centavosOf(line.amount), 0),
    );
  return {
    startMonth: `${MONTHS[request.startMonthId - 1]} 2026`,
    cash: sum('cash'),
    check: sum('check'),
    accounts: request.accounts.map(({ id, amount }) => ({
      label: accountLabel(id),
      amount: pesos(centavosOf(amount)),
    })),
  };
}

function undepositedItems(): DepositItemInfo[] {
  const used = new Set(posted().flatMap((deposit) => deposit.items.map((item) => item.key)));
  const onHand = (opening?.lines ?? []).map((line, index) => ({
    key: `opening-${index + 1}`,
    description: line.description,
    date: monthStart(opening!.startMonthId),
    form: line.form === 'cash' ? 'Cash' : 'Checks',
    amount: pesos(centavosOf(line.amount)),
  }));
  const reported = rcds
    .filter((rcd) => rcd.reason === null)
    .flatMap((rcd) =>
      [
        { part: 'cash', form: 'Cash', amount: rcd.report.cash },
        { part: 'check', form: 'Checks', amount: rcd.report.check },
      ].map(({ part, form, amount }) => ({
        key: `rcd-${rcd.id}-${part}`,
        description: `RCD ${rcd.number}`,
        date: rcd.to,
        form,
        amount,
      })),
    );
  return [...onHand, ...reported].filter(
    (item) => !used.has(item.key) && centavosOf(item.amount) > 0,
  );
}

function depositForm(): DepositFormInfo {
  const active = bankAccounts.filter((account) => account.active);
  return {
    notReady: !active.length
      ? 'Add a bank account first, on the Bank accounts tab.'
      : opening
        ? ''
        : 'Save the opening balances first, on the Opening balances tab.',
    today: MOCK_TODAY,
    earliest: opening ? monthStart(opening.startMonthId) : '',
    accounts: active.map(({ id }) => ({ id, label: accountLabel(id) })),
    items: undepositedItems(),
  };
}

function previewDepositOf(request: DepositRequest): DepositPreviewInfo {
  if (!request.reference.trim()) {
    throw refuse(
      'failed',
      'The deposit slip reference is not valid: it is required. Nothing was changed.',
    );
  }
  const items = undepositedItems().filter((item) => request.items.includes(item.key));
  if (items.length === 0) {
    throw refuse(
      'failed',
      'The deposit is not valid: tick at least one collection. Nothing was changed.',
    );
  }
  const late = items.find((item) => item.date > request.date);
  if (late) {
    throw refuse(
      'failed',
      `The deposit was not posted: ${late.description} has collections up to ${late.date}, after the deposit date. Nothing was changed.`,
    );
  }
  return {
    date: request.date,
    account: accountLabel(request.bankAccountId),
    reference: request.reference.trim(),
    items,
    total: pesos(items.reduce((sum, item) => sum + centavosOf(item.amount), 0)),
  };
}

function depositDetail(id: number): DepositDetailInfo {
  const deposit = deposits[id - 1]!;
  return {
    deposit: {
      id,
      date: deposit.request.date,
      account: accountLabel(deposit.request.bankAccountId),
      reference: deposit.request.reference,
      total: pesos(deposit.items.reduce((sum, item) => sum + centavosOf(item.amount), 0)),
      status: deposit.reason ? 'Cancelled' : 'Posted',
      reason: deposit.reason,
      canCancel: !deposit.reason,
    },
    items: deposit.items,
  };
}

function depositsInfo(): DepositsInfo {
  return {
    deposits: deposits.map(({ id }) => depositDetail(id).deposit).reverse(),
    page: 1,
    pages: 1,
    total: deposits.length,
  };
}

// Bank credits and cashbooks (M3-05, M3-06). The real rules are tested in Rust
// (crates/storage/tests/cashbook.rs and cashbook_commands.rs).
function bankCreditForm(): BankCreditFormInfo {
  const { notReady, today, earliest, accounts: bankAccountOptions } = depositForm();
  const { accounts, funds, defaultFundId, maxLines } = receiptForm();
  return {
    notReady,
    today,
    earliest,
    bankAccounts: bankAccountOptions,
    accounts,
    funds,
    defaultFundId,
    maxLines,
  };
}

function previewCredit(request: BankCreditRequest): BankCreditPreviewInfo {
  if (!request.reference.trim()) {
    throw refuse('failed', 'The bank reference is not valid: it is required. Nothing was changed.');
  }
  const { centavos, lines } = linesOf(request.lines);
  if (
    credits.some(
      ({ request: other, reason }) =>
        !reason &&
        other.date === request.date &&
        other.bankAccountId === request.bankAccountId &&
        other.reference === request.reference.trim(),
    )
  ) {
    throw refuse(
      'failed',
      'The bank credit was not posted: a credit with this bank account, date and reference is already recorded. Nothing was changed.',
    );
  }
  return {
    date: request.date,
    account: accountLabel(request.bankAccountId),
    reference: request.reference.trim(),
    source: request.source.trim(),
    lines: lines.map(({ label, amount }) => ({ label, amount })),
    total: pesos(centavos),
  };
}

function creditDetail(id: number): BankCreditDetailInfo {
  const { request, reason } = credits[id - 1]!;
  const { centavos, lines } = linesOf(request.lines);
  return {
    credit: {
      id,
      date: request.date,
      account: accountLabel(request.bankAccountId),
      reference: request.reference,
      source: request.source,
      total: pesos(centavos),
      status: reason ? 'Cancelled' : 'Posted',
      reason,
      canCancel: !reason,
    },
    lines: lines.map(({ label, amount }) => ({ label, amount })),
  };
}

function cashbookMonths() {
  const start = opening?.startMonthId ?? 13;
  return MONTHS.map((name, index) => ({ id: index + 1, label: `${name} 2026` }))
    .filter(({ id }) => id >= start)
    .reverse();
}

function cashbook({ monthId, bankAccountId }: CashbookRequest): CashbookInfo {
  const month = cashbookMonths().find(({ id }) => id === monthId);
  if (!month || !opening) throw refuse('failed', 'The month was not found.');
  const total = (deposit: MockDeposit) =>
    deposit.items.reduce((sum, item) => sum + centavosOf(item.amount), 0);
  const entry = (date: string, particulars: string, reference: string, centavos: number) => ({
    date,
    particulars,
    reference,
    centavos,
  });
  const all =
    bankAccountId === null
      ? [
          ...rcds
            .filter((rcd) => rcd.reason === null)
            .map((rcd) =>
              entry(
                rcd.to,
                `Collections of ${rcd.from} to ${rcd.to}`,
                rcd.number,
                centavosOf(rcd.report.total),
              ),
            ),
          ...posted().map((deposit) =>
            entry(
              deposit.request.date,
              `Deposit to ${accountLabel(deposit.request.bankAccountId)}`,
              deposit.request.reference,
              -total(deposit),
            ),
          ),
        ]
      : [
          ...posted()
            .filter((deposit) => deposit.request.bankAccountId === bankAccountId)
            .map((deposit) =>
              entry(
                deposit.request.date,
                'Deposit of collections',
                deposit.request.reference,
                total(deposit),
              ),
            ),
          ...credits
            .filter(({ request, reason }) => !reason && request.bankAccountId === bankAccountId)
            .map(({ request }) =>
              entry(
                request.date,
                request.source,
                request.reference,
                linesOf(request.lines).centavos,
              ),
            ),
          ...vouchers
            .filter(({ request, reason }) => !reason && request.bankAccountId === bankAccountId)
            .map((voucher) =>
              entry(
                voucher.request.date,
                `${payeeOf(voucher.request).name}, ${voucherNumber(voucher)}`,
                `Check ${voucher.checks[voucher.checks.length - 1]!.number}`,
                -voucherTotal(voucher.request),
              ),
            ),
        ];
  const from = monthStart(monthId);
  const inMonth = all
    .filter(({ date }) => date.slice(0, 7) === from.slice(0, 7))
    .sort((a, b) => a.date.localeCompare(b.date));
  const start =
    bankAccountId === null
      ? opening.lines.reduce((sum, line) => sum + centavosOf(line.amount), 0)
      : centavosOf(opening.accounts.find(({ id }) => id === bankAccountId)?.amount ?? '0');
  const before = all
    .filter(({ date }) => date < from)
    .reduce((sum, { centavos }) => sum + centavos, start);
  const sumOf = (amounts: number[]) => amounts.reduce((sum, amount) => sum + amount, 0);
  const received = sumOf(inMonth.map(({ centavos }) => Math.max(centavos, 0)));
  const paid = sumOf(inMonth.map(({ centavos }) => Math.max(-centavos, 0)));
  let balance = before;
  const closing = closings.find((c) => c.monthId === monthId && !c.reopened);
  const account = bankAccounts.find(({ id }) => id === bankAccountId);
  const waiting = unreported('').filter((receipt) => receipt.status === 'Posted');
  return {
    month: month.label,
    opening: pesos(before),
    lines: inMonth.map(({ centavos, ...line }) => {
      balance += centavos;
      return {
        ...line,
        received: centavos > 0 ? pesos(centavos) : '',
        paid: centavos < 0 ? pesos(-centavos) : '',
        balance: pesos(balance),
      };
    }),
    totalIn: pesos(received),
    totalOut: pesos(paid),
    closing: pesos(balance),
    unreported:
      bankAccountId === null && waiting.length > 0
        ? `${waiting.length} receipts, ${pesos(sumOf(waiting.map((r) => r.centavos)))} in all, are not in an RCD yet, so they are not in this book.`
        : '',
    ...(closing?.names ?? namesNow()),
    bank: account ? `${account.bankName}, ${account.branch}` : '',
    accountName: account?.accountName ?? '',
    accountNumber: account?.accountNumber ?? '',
    closedOn: closing ? 'Friday, 18 December 2026' : '',
    printedOn: 'Friday, 18 December 2026',
  };
}

// Closing months (M3-07). The real rules are tested in Rust
// (crates/storage/tests/month_closing.rs).
interface MockClosing {
  monthId: number;
  names: ReturnType<typeof namesNow>;
  /** Why it was reopened, or empty while the month is closed. */
  reopened: string;
}
const closings: MockClosing[] = [];

function namesNow() {
  return {
    barangayName: profile?.barangayName ?? '',
    municipality: profile?.municipality ?? '',
    province: profile?.province ?? '',
    treasurerName: signatories.treasurerName,
  };
}

function monthsInfo(role: string): MonthsInfo {
  const closed = closings.filter((c) => !c.reopened).map((c) => c.monthId);
  const newest = Math.max(0, ...closed);
  const next = newest ? newest + 1 : (opening?.startMonthId ?? 0);
  return {
    months: cashbookMonths()
      .filter(({ id }) => id <= Number(MOCK_TODAY.slice(5, 7)))
      .map(({ id, label }): MonthInfo => {
        const last = closings.filter((c) => c.monthId === id).at(-1);
        return {
          id,
          label,
          status: closed.includes(id) ? 'Closed' : 'Open',
          note: !last
            ? ''
            : last.reopened
              ? `Reopened on Friday, 18 December 2026 by Ana Admin: ${last.reopened}`
              : 'Closed on Friday, 18 December 2026 by Tess Treasurer',
          canClose: role === 'treasurer' && id === next,
          canReopen: role === 'administrator' && id === newest,
        };
      }),
  };
}

function previewClose(id: number): ClosePreviewInfo {
  const last = new Date(Date.UTC(2026, id, 0)).toISOString().slice(0, 10);
  const treasury = cashbook({ monthId: id, bankAccountId: null });
  const waiting = unreported(last).length;
  return {
    month: treasury.month,
    blocked: [
      ...(last >= MOCK_TODAY ? [`The month has not ended yet. Its last day is ${last}`] : []),
      ...(waiting
        ? [
            `Receipts of this month that are not in an RCD, cancelled ones included: ${waiting}. Post their RCD first, on the Collections page`,
          ]
        : []),
    ],
    warnings:
      treasury.closing === pesos(0)
        ? []
        : [
            `${treasury.closing} was still not deposited on the last day of the month. Check that it was deposited after it. A deposit dated in the next month can still be posted`,
          ],
    balances: [
      { label: 'Cash in treasury', amount: treasury.closing },
      ...bankAccounts.map((account) => ({
        label: accountLabel(account.id),
        amount: cashbook({ monthId: id, bankAccountId: account.id }).closing,
      })),
    ],
    treasurerName: signatories.treasurerName,
  };
}

if (config.collectionsReady) {
  saveBooklet({ first: '0000051', last: '0000200', receivedOn: '2026-12-01' }, null);
  for (let i = 0; i < (config.receipts ?? 0); i++) {
    addReceipt(
      {
        bookletId: 1,
        number: digits(booklets[0]!, 51 + i),
        date: i < 5 ? '2026-12-10' : '2026-12-17',
        payor: `Synthetic Payor ${i + 1}`,
        ...(config.rcdPosted && i === 0
          ? {
              paymentMode: 'check',
              checkBank: 'Synthetic Bank',
              checkNumber: '123',
              checkDate: '2026-12-10',
            }
          : { paymentMode: 'cash', checkBank: '', checkNumber: '', checkDate: '' }),
        lines: [{ accountId: 2, fundId: 1, amount: '50.00' }],
      },
      null,
      false,
    );
  }
  if (config.depositsReady) {
    saveBankAccount(
      {
        bankName: 'Synthetic Bank',
        branch: 'Main',
        accountName: 'Barangay Synthetic',
        accountNumber: '00-1234-5',
      },
      null,
    );
    opening = {
      startMonthId: config.startMonth ?? 12,
      lines: [{ description: 'Old collections', form: 'cash', amount: '1,000.00' }],
      accounts: [{ id: 1, amount: '50,000.00' }],
    };
    for (let i = 1; i <= (config.bankCredits ?? 0); i++) {
      credits.push({
        request: {
          date: '2026-12-10',
          bankAccountId: 1,
          reference: `CM-${100 + i}`,
          source: 'National Tax Allotment',
          lines: [{ accountId: 2, fundId: 1, amount: '100.00' }],
        },
        reason: '',
      });
    }
  }
  if (config.rcdPosted) postRcd(MOCK_TODAY);
  for (let i = 0; i < (config.monthsClosed ?? 0); i++) {
    closings.push({ monthId: opening!.startMonthId + i, names: namesNow(), reopened: '' });
  }
}

// Budgets (M5-02, M5-03). The real rules are tested in Rust (crates/storage/tests/budget.rs and
// budget_commands.rs).
interface MockBudgetItem {
  id: number;
  accountId: number;
  fundId: number;
  expenseClass: string;
  centavos: number;
}
interface MockBudget {
  id: number;
  supplemental: boolean;
  source: string;
  year: number;
  number: string;
  date: string;
  status: 'Draft' | 'Posted' | 'Cancelled';
  reason: string;
  items: MockBudgetItem[];
}
const EXPENSE_CLASSES = [
  { key: 'ps', label: 'Personal Services' },
  { key: 'mooe', label: 'Maintenance and Other Operating Expenses' },
  { key: 'fe', label: 'Financial Expenses' },
  { key: 'co', label: 'Capital Outlay' },
];
const FUNDING_SOURCES = [
  { key: 'new_revenue', label: 'New revenue' },
  { key: 'excess_collections', label: 'Collections above the estimate' },
  { key: 'savings', label: 'Savings' },
  { key: 'realignment', label: 'Realignment' },
];
/** Marked items, as `year:account:fund`. */
const continuing = new Set<string>();
let budgets: MockBudget[] = [];
let nextBudgetId = 1;
let nextBudgetItemId = 1;

function budgetRefused(reason: string): CommandError {
  return refuse('failed', `This budget change was refused: ${reason}. Nothing was changed.`);
}

function hasBudget(year: number, supplemental: boolean, status: MockBudget['status']): boolean {
  return budgets.some(
    (b) => b.year === year && b.supplemental === supplemental && b.status === status,
  );
}

function canStartBudget(year: number, supplemental: boolean): boolean {
  const annual = hasBudget(year, false, 'Posted');
  return !hasBudget(year, supplemental, 'Draft') && annual === supplemental;
}

function budgetById(id: number): MockBudget {
  const budget = budgets.find((b) => b.id === id);
  if (!budget) throw refuse('failed', 'The budget was not found. Nothing was changed.');
  return budget;
}

function budgetDraft(id: number): MockBudget {
  const budget = budgetById(id);
  if (budget.status !== 'Draft') {
    throw budgetRefused('it is already posted, and a posted budget is only cancelled');
  }
  return budget;
}

function startBudget(year: number, supplemental: boolean, from?: MockBudget): MockBudget {
  if (!canStartBudget(year, supplemental))
    throw budgetRefused('this year already has a draft or a budget');
  const budget: MockBudget = {
    id: nextBudgetId++,
    supplemental,
    source: from?.source ?? '',
    year,
    number: from?.number ?? '',
    date: from?.date ?? '',
    status: 'Draft',
    reason: '',
    items: (from?.items ?? []).map((item) => ({ ...item, id: nextBudgetItemId++ })),
  };
  budgets.push(budget);
  return budget;
}

function budgetEntry(budget: MockBudget): BudgetEntryInfo {
  const manages = signedIn?.role === 'treasurer';
  return {
    id: budget.id,
    year: budget.year,
    supplemental: budget.supplemental,
    fundingSource: budget.source,
    fundingLabel: FUNDING_SOURCES.find(({ key }) => key === budget.source)?.label ?? '',
    ordinanceNumber: budget.number,
    ordinanceDate: budget.date,
    itemCount: budget.items.length,
    total: budgetTotals(budget.items).total,
    status: budget.status,
    reason: budget.reason,
    canEdit: manages && budget.status === 'Draft',
    canCancel: manages && budget.status === 'Posted',
    canCopy:
      manages && budget.status === 'Cancelled' && canStartBudget(budget.year, budget.supplemental),
  };
}

function budgetTotals(items: MockBudgetItem[]): BudgetTotalsInfo {
  const sum = (some: MockBudgetItem[]) =>
    signed(some.reduce((total, item) => total + item.centavos, 0));
  const group = (label: string, some: MockBudgetItem[]) =>
    some.length ? [{ label, amount: sum(some) }] : [];
  return {
    classes: EXPENSE_CLASSES.flatMap(({ key, label }) =>
      group(
        label,
        items.filter((item) => item.expenseClass === key),
      ),
    ),
    funds: funds.flatMap(({ id, code, name }) =>
      group(
        `${code} ${name}`,
        items.filter((item) => item.fundId === id),
      ),
    ),
    added: sum(items.filter((item) => item.centavos > 0)),
    reduced: sum(items.filter((item) => item.centavos < 0)).replace('-', ''),
    total: sum(items),
  };
}

function signed(centavos: number): string {
  return (centavos < 0 ? '-' : '') + pesos(Math.abs(centavos));
}

function budgetItems(items: MockBudgetItem[], year = 0): BudgetItemInfo[] {
  const order = (item: MockBudgetItem) =>
    EXPENSE_CLASSES.findIndex(({ key }) => key === item.expenseClass);
  return [...items]
    .sort((a, b) => order(a) - order(b) || a.fundId - b.fundId || a.accountId - b.accountId)
    .map((item) => {
      const account = accounts.find((a) => a.id === item.accountId)!;
      return {
        id: item.id,
        accountId: item.accountId,
        fundId: item.fundId,
        expenseClass: item.expenseClass,
        classLabel: EXPENSE_CLASSES[order(item)]!.label,
        account: `${account.code} ${account.title}`,
        fund: funds.find((fund) => fund.id === item.fundId)!.code,
        amount: signed(item.centavos),
        reduces: item.centavos < 0,
        continuing: continuing.has(`${year}:${item.accountId}:${item.fundId}`),
      };
    });
}

function budgetDetail(budget: MockBudget): BudgetDetailInfo {
  return {
    entry: budgetEntry(budget),
    items: budgetItems(budget.items),
    totals: budgetTotals(budget.items),
  };
}

function budgetForm(role: string): BudgetFormInfo {
  const manages = role === 'treasurer';
  const active = funds.filter((fund) => fund.active);
  return {
    notReady: fiscalYears.length
      ? ''
      : manages
        ? 'Add a fiscal year first, on the Fiscal years page.'
        : 'There is no budget yet. The Treasurer adds a fiscal year first.',
    years: fiscalYearsInfo().years.map(({ year }) => ({ id: year, label: String(year) })),
    yearId: fiscalYears.some(({ year }) => year === 2026)
      ? 2026
      : (fiscalYearsInfo().years[0]?.year ?? 0),
    today: MOCK_TODAY,
    accounts: manages
      ? accounts
          .filter((a) => a.active && a.accountClass === 'expense')
          .map((a) => ({ id: a.id, label: `${a.code} ${a.title}` }))
      : [],
    funds: manages ? active.map((f) => ({ id: f.id, label: `${f.code} ${f.name}` })) : [],
    defaultFundId: manages ? (active[0]?.id ?? null) : null,
    classes: EXPENSE_CLASSES,
    sources: FUNDING_SOURCES,
  };
}

/** Each item of a year's posted budgets, with their changes added up. */
function postedBudgetItems(year: number): MockBudgetItem[] {
  const items: MockBudgetItem[] = [];
  for (const line of budgets
    .filter((b) => b.year === year && b.status === 'Posted')
    .flatMap((b) => b.items)) {
    const item = items.find((i) => i.accountId === line.accountId && i.fundId === line.fundId);
    if (item) item.centavos += line.centavos;
    else items.push({ ...line });
  }
  return items;
}

function budgetInfo(year: number): BudgetInfo {
  const ofYear = budgets.filter((b) => b.year === year).reverse();
  const items = postedBudgetItems(year);
  const manages = signedIn?.role === 'treasurer';
  const carried = fiscalYears
    .filter((other) => other.year < year)
    .flatMap((other) =>
      postedBudgetItems(other.year)
        .filter((item) => continuing.has(`${other.year}:${item.accountId}:${item.fundId}`))
        .map((item) => ({ year: other.year, item })),
    );
  return {
    items: budgetItems(items, year),
    totals: budgetTotals(items),
    entries: ofYear.filter((b) => !b.supplemental).map(budgetEntry),
    canStart: manages && canStartBudget(year, false),
    supplementals: ofYear.filter((b) => b.supplemental).map(budgetEntry),
    canStartSupplemental: manages && canStartBudget(year, true),
    canMark: manages,
    continuing: carried.map((c) => ({ year: c.year, item: budgetItems([c.item], c.year)[0]! })),
    continuingTotal: budgetTotals(carried.map(({ item }) => item)).total,
  };
}

// Disbursement vouchers and checks (M6-04, M6-07). The real rules are tested in Rust
// (crates/storage/tests/vouchers.rs and disbursements_commands.rs).
function voucherNumber({ id, request }: MockVoucher): string {
  return `${request.date.slice(0, 7)}-${String(id).padStart(4, '0')}`;
}

function voucherTotal(request: VoucherRequest): number {
  return request.lines.reduce((sum, line) => sum + centavosOf(line.amount), 0);
}

function payeeOf(request: VoucherRequest) {
  const supplier = suppliers.find(({ id }) => id === request.supplierId);
  if (supplier) return { name: supplier.name, address: supplier.address, tin: supplier.tin };
  return { name: request.payeeName, address: request.payeeAddress, tin: request.payeeTin };
}

/** What posted vouchers dated up to `until` charge to a budget item. */
function obligatedOf(itemId: number, until: string): number {
  return vouchers
    .filter(({ request, reason }) => !reason && request.date <= until)
    .flatMap(({ request }) => request.lines)
    .filter((line) => line.itemId === itemId)
    .reduce((sum, line) => sum + centavosOf(line.amount), 0);
}

function chargeableItems(date: string) {
  return postedBudgetItems(Number(date.slice(0, 4))).map((item) => {
    const { account, fund } = budgetItems([item])[0]!;
    const left = item.centavos - obligatedOf(item.id, '9999');
    return { id: item.id, name: `${account} (${fund})`, left };
  });
}

function voucherForm(asked: string): VoucherFormInfo {
  const date = asked || MOCK_TODAY;
  const { notReady, today, earliest, accounts: bankAccountOptions } = depositForm();
  const items = chargeableItems(date);
  return {
    notReady,
    today,
    earliest,
    bankAccounts: bankAccountOptions,
    suppliers: suppliers.filter((s) => s.active).map(({ id, name }) => ({ id, label: name })),
    items: items.map(({ id, name, left }) => ({ id, label: `${name}: ${pesos(left)} left` })),
    itemsNote: items.length
      ? ''
      : `No budget is posted for ${date.slice(0, 4)}. Post it first, on the Budget page.`,
    maxLines: 10,
  };
}

function checkNumberOf(text: string, bankAccountId: number): string {
  const number = text.trim();
  if (!/^\d+$/.test(number)) {
    throw refuse('failed', 'The check number is not valid: use digits only. Nothing was changed.');
  }
  const same = (other: string) => Number(other) === Number(number);
  const used = vouchers.find(
    (v) => v.request.bankAccountId === bankAccountId && v.checks.some((c) => same(c.number)),
  );
  if (used) {
    throw refuse(
      'failed',
      `The voucher was not posted: check ${number} of this bank account is already used by voucher ${voucherNumber(used)}. Nothing was changed.`,
    );
  }
  return number;
}

function previewVoucherOf(request: VoucherRequest): VoucherPreviewInfo {
  const payee = payeeOf(request);
  if (!payee.name.trim()) {
    throw refuse('failed', 'The payee name is not valid: it is required. Nothing was changed.');
  }
  const checkNumber = checkNumberOf(request.checkNumber, request.bankAccountId);
  const items = chargeableItems(request.date);
  const lines = request.lines.map(({ itemId, amount }) => {
    const item = items.find(({ id }) => id === itemId);
    if (!item) throw refuse('failed', 'The budget item was not found. Nothing was changed.');
    const centavos = centavosOf(amount);
    if (centavos > item.left) {
      throw refuse(
        'failed',
        `The voucher was not posted: ${item.name} has only ${pesos(item.left)} left to obligate. Nothing was changed.`,
      );
    }
    return { label: item.name, amount: pesos(centavos) };
  });
  const total = voucherTotal(request);
  const { bankAccountId } = request;
  const book = cashbook({ monthId: Number(request.date.slice(5, 7)), bankAccountId });
  const inBank = centavosOf(book.closing);
  return {
    date: request.date,
    ...payee,
    payee: payee.name,
    particulars: request.particulars,
    account: accountLabel(bankAccountId),
    checkNumber,
    lines,
    total: pesos(total),
    warning:
      total > inBank
        ? `This check is more than the bank book can cover: ${pesos(inBank)} on this date, counting later entries. Check that every deposit and bank credit is recorded.`
        : '',
  };
}

function voucherInfo(voucher: MockVoucher): VoucherInfo {
  return {
    id: voucher.id,
    number: voucherNumber(voucher),
    date: voucher.request.date,
    payee: payeeOf(voucher.request).name,
    particulars: voucher.request.particulars,
    account: accountLabel(voucher.request.bankAccountId),
    checkNumber: voucher.checks[voucher.checks.length - 1]!.number,
    total: pesos(voucherTotal(voucher.request)),
    status: voucher.reason ? 'Cancelled' : 'Posted',
    reason: voucher.reason,
  };
}

function checksOf(voucher: MockVoucher): CheckInfo[] {
  const { date, payee, total: amount, account, number } = voucherInfo(voucher);
  return voucher.checks.map((check, index) => ({
    id: voucher.id * 100 + index,
    date,
    number: check.number,
    account,
    voucher: number,
    payee,
    amount,
    status: check.reason ? 'Cancelled' : 'Issued',
    reason: check.reason,
  }));
}

function voucherById(id: number): MockVoucher {
  const voucher = vouchers.find((v) => v.id === id);
  if (!voucher) throw refuse('failed', 'The voucher was not found. Nothing was changed.');
  return voucher;
}

function voucherDetail(voucher: MockVoucher): VoucherDetailInfo {
  const { address, tin } = payeeOf(voucher.request);
  const items = chargeableItems(voucher.request.date);
  const isOpen = !voucher.reason && signedIn?.role === 'treasurer';
  return {
    voucher: voucherInfo(voucher),
    address,
    tin,
    lines: voucher.request.lines.map(({ itemId, amount }) => ({
      label: items.find(({ id }) => id === itemId)!.name,
      amount: pesos(centavosOf(amount)),
    })),
    checks: checksOf(voucher),
    canCancel: isOpen,
    canReplaceCheck: isOpen,
  };
}

/** One page of a list, newest first, 50 to a page as in Rust. */
function pageOf<T>(all: T[], page: number) {
  const pages = Math.max(1, Math.ceil(all.length / 50));
  return { page, pages, shown: [...all].reverse().slice((page - 1) * 50, page * 50) };
}

function vouchersInfo(query: string, asked: number): VouchersInfo {
  const wanted = query.trim().toLowerCase();
  const found = vouchers.filter((voucher) => {
    const { number, payee, particulars } = voucherInfo(voucher);
    const texts = [number, payee, particulars, ...voucher.checks.map((check) => check.number)];
    return texts.some((text) => text.toLowerCase().includes(wanted));
  });
  const { page, pages, shown } = pageOf(found, asked);
  return {
    vouchers: shown.map(voucherInfo),
    page,
    pages,
    total: found.length,
    canPost: signedIn?.role === 'treasurer',
  };
}

function checkRegister(request: ListChecksRequest): CheckRegisterInfo {
  const some = vouchers.filter(
    ({ request: { bankAccountId, date } }) =>
      (request.bankAccountId === null || request.bankAccountId === bankAccountId) &&
      (request.monthId === null || request.monthId === Number(date.slice(5, 7))),
  );
  const all = some.flatMap(checksOf);
  const issued = all.filter((check) => !check.reason);
  const { page, pages, shown } = pageOf(all, request.page);
  return {
    accounts: bankAccounts.map(({ id }) => ({ id, label: accountLabel(id) })),
    months: cashbookMonths(),
    checks: shown,
    page,
    pages,
    issued: issued.length,
    cancelled: all.length - issued.length,
    issuedTotal: pesos(issued.reduce((sum, check) => sum + centavosOf(check.amount), 0)),
  };
}

function reasonOf(text: string): string {
  if (!text.trim()) {
    throw refuse('failed', 'The reason is not valid: it is required. Nothing was changed.');
  }
  return text.trim();
}

/** Rust adds up the statement; the stand-in mimics it (M5-06). */
function saobInfo(year: number, asked: number): SaobInfo {
  const month = asked || (year < 2026 ? 12 : year > 2026 ? 1 : 12);
  const until = `${year}-${String(month).padStart(2, '0')}-31`;
  const months = Array.from({ length: 12 }, (_, index) => ({
    id: index + 1,
    label: new Date(2026, index, 1).toLocaleString('en-US', { month: 'long' }),
  }));
  const name = months[month - 1]!.label;
  interface Line extends MockBudgetItem {
    year: number;
    amounts: [original: number, supplemental: number];
  }
  const linesOfYear = (of: number) => {
    const lines: Line[] = [];
    for (const budget of budgets) {
      if (budget.year !== of || budget.status !== 'Posted') continue;
      if (budget.supplemental && budget.date > until) continue;
      for (const item of budget.items) {
        let line = lines.find((l) => l.accountId === item.accountId && l.fundId === item.fundId);
        if (!line) lines.push((line = { ...item, year: of, amounts: [0, 0] }));
        line.amounts[budget.supplemental ? 1 : 0] += item.centavos;
      }
    }
    return lines.sort((a, b) => a.fundId - b.fundId || a.accountId - b.accountId);
  };
  const sum = (lines: Line[]): SaobAmountsInfo => {
    const add = (index: 0 | 1) => lines.reduce((total, line) => total + line.amounts[index], 0);
    const total = add(0) + add(1);
    const used = lines.reduce((some, line) => some + obligatedOf(line.id, until), 0);
    return {
      original: signed(add(0)),
      supplemental: signed(add(1)),
      total: signed(total),
      obligations: pesos(used),
      balance: signed(total - used),
    };
  };
  const part = (lines: Line[]): SaobPartInfo => ({
    classes: EXPENSE_CLASSES.flatMap(({ key, label }) => {
      const some = lines.filter((line) => line.expenseClass === key);
      if (!some.length) return [];
      const items = some.map((line) => {
        const account = accounts.find((a) => a.id === line.accountId)!;
        return {
          year: line.year,
          account: `${account.code} ${account.title}`,
          fund: funds.find((fund) => fund.id === line.fundId)!.code,
          amounts: sum([line]),
        };
      });
      return [{ label, items, subtotal: sum(some) }];
    }),
    total: sum(lines),
  });
  const current = linesOfYear(year);
  const carried = fiscalYears
    .filter((other) => other.year < year)
    .flatMap((other) => linesOfYear(other.year))
    .filter((l) => continuing.has(`${l.year}:${l.accountId}:${l.fundId}`))
    .filter(({ amounts }) => amounts[0] + amounts[1] > 0);
  return {
    year,
    month,
    months,
    asOf: `${new Date(year, month, 0).getDate()} ${name} ${year}`,
    state:
      until > MOCK_TODAY ? `${name} ${year} has not ended yet, so these figures may change.` : '',
    obligationsNote:
      'Obligations are the disbursement vouchers posted in this app. An amount owed but not yet paid by check is not included.',
    layoutNote: 'Provisional layout, not yet checked against the official COA form.',
    current: part(current),
    continuing: part(carried),
    total: sum([...current, ...carried]),
    barangayName: profile?.barangayName ?? '',
    municipality: profile?.municipality ?? '',
    province: profile?.province ?? '',
    punongBarangayName: signatories.punongBarangayName,
    printedOn: 'Friday, 18 December 2026',
  };
}

function saveBudgetItem(request: SaveBudgetItemRequest): MockBudget {
  const { id, itemId, accountId, fundId, expenseClass, amount, reduces } = request;
  const budget = budgetDraft(id);
  const invalid = (what: string, why: string) =>
    refuse('failed', `The ${what} is not valid: ${why}. Nothing was changed.`);
  if (!expenseClass) throw invalid('expense class', 'choose one from the list');
  if (!accountId) throw invalid('account', 'choose an expense account');
  const centavos = centavosOf(amount) * (reduces ? -1 : 1);
  if (
    budget.items.some(
      (item) => item.id !== itemId && item.accountId === accountId && item.fundId === fundId,
    )
  ) {
    throw budgetRefused('this account and fund are already in the budget. Edit that item instead');
  }
  const item = { id: itemId ?? nextBudgetItemId++, accountId, fundId, expenseClass, centavos };
  budget.items = [...budget.items.filter((other) => other.id !== itemId), item];
  return budget;
}

function checkBudget(id: number): MockBudget {
  const budget = budgetDraft(id);
  if (!budget.items.length) throw budgetRefused('add at least one item');
  if (budget.supplemental) {
    const { added, reduced } = budgetTotals(budget.items);
    if (!budget.source) throw budgetRefused('choose where the money comes from');
    if (['savings', 'realignment'].includes(budget.source) && added !== reduced) {
      throw budgetRefused(
        `money that is moved must add up to zero, but ${added} is added and ${reduced} is taken out`,
      );
    }
  }
  if (!budget.number) {
    throw refuse(
      'failed',
      'The ordinance number is not valid: it is required. Nothing was changed.',
    );
  }
  if (!budget.date) {
    throw refuse('failed', 'The ordinance date is not valid: it is required. Nothing was changed.');
  }
  return budget;
}

if (config.budgetItems) {
  const budget = startBudget(2026, false);
  Object.assign(budget, { number: 'Ordinance No. 1', date: '2025-10-15', status: 'Posted' });
  for (let i = 0; i < config.budgetItems; i++) {
    addAccount(`5-09-${100 + i}`, 'expense', `Synthetic Expense ${i + 1}`);
    budget.items.push({
      id: nextBudgetItemId++,
      accountId: accounts.at(-1)!.id,
      fundId: 1,
      expenseClass: 'mooe',
      centavos: 10000,
    });
  }
  for (let id = 1; id <= (config.vouchers ?? 0); id++) {
    const number = String(5000 + id);
    vouchers.push({
      id,
      request: {
        date: '2026-12-10',
        supplierId: null,
        payeeName: `Synthetic Payee ${id}`,
        payeeAddress: '',
        payeeTin: '',
        particulars: 'Synthetic payment',
        bankAccountId: 1,
        checkNumber: number,
        lines: [{ itemId: budget.items[0]!.id, amount: '1.00' }],
      },
      reason: '',
      checks: [{ number, reason: '' }],
    });
  }
}

// Users, audit log and About (M1-13). The real rules are tested in Rust
// (crates/storage/tests/user_commands.rs); this only mimics the replies.
/** The synthetic temporary password every create or reset hands out. */
export const MOCK_TEMPORARY_PASSWORD = 'TEMP7K2M9QX4';
const MOCK_NEW_RECOVERY_CODE = 'NEWCD-EFGHJ-KMNPQ-RSTVW';
const MOCK_SETUP_RECOVERY_CODE = 'SETUP-0AB12-CD34E-FG56H';

function usersInfo(me: MockUser): UsersInfo {
  const listed = [...users].sort((a, b) => Number(b.active !== false) - Number(a.active !== false));
  return {
    users: listed.map((user) => {
      const active = user.active !== false;
      const isYou = user === me;
      const open = active && !isYou;
      return {
        id: users.indexOf(user) + 1,
        username: user.username,
        fullName: user.fullName,
        role: user.role,
        roleName: user.roleName,
        status: !active
          ? 'Deactivated'
          : user.mustChangePassword
            ? 'Must change password'
            : 'Active',
        isYou,
        canResetPassword: open && user.role !== 'administrator',
        canChangeRole: open,
        canDeactivate: open,
      };
    }),
    roles: [
      { key: 'administrator', name: 'Administrator' },
      { key: 'treasurer', name: 'Treasurer' },
    ],
  };
}

function userById(id: unknown): MockUser {
  const user = typeof id === 'number' ? users[id - 1] : undefined;
  if (!user) throw refuse('failed', 'The user account was not found.');
  return user;
}

function roleName(key: string): string {
  if (key === 'administrator') return 'Administrator';
  if (key === 'treasurer') return 'Treasurer';
  throw refuse(
    'failed',
    `The ${key || 'chosen'} role cannot be given to an account. Choose Administrator or Treasurer. Nothing was changed.`,
  );
}

function changeResult(
  me: MockUser,
  user: MockUser,
  temporary: boolean,
  code: boolean,
): UserChangeResult {
  return {
    users: usersInfo(me),
    username: user.username,
    temporaryPassword: temporary ? MOCK_TEMPORARY_PASSWORD : null,
    recoveryCode: code ? MOCK_NEW_RECOVERY_CODE : null,
  };
}

const auditEntries: AuditEntryInfo[] = Array.from({ length: config.auditEntries ?? 60 }, (_, i) => {
  const minute = String(i % 60).padStart(2, '0');
  const hour = String(8 + Math.floor(i / 60)).padStart(2, '0');
  return {
    id: i + 1,
    when: `2026-12-18 ${hour}:${minute}:00`,
    user: i === 0 ? 'System' : 'admin',
    action: i % 2 === 0 ? 'settings.update' : 'funds.update',
    record: i % 2 === 0 ? 'settings' : `fund ${i}`,
    fields:
      i % 2 === 0
        ? [{ name: 'value', before: '10', after: '15' }]
        : [{ name: 'name', before: 'Old Synthetic Fund', after: 'New Synthetic Fund' }],
  };
}).reverse();

function auditLogInfo(from: string, to: string, page: number): AuditLogInfo {
  if (from && to && from > to) {
    throw refuse('failed', 'The "from" date is after the "to" date.');
  }
  const matching = auditEntries.filter((entry) => {
    const day = entry.when.slice(0, 10);
    return (!from || day >= from) && (!to || day <= to);
  });
  const pages = Math.max(1, Math.ceil(matching.length / 50));
  const shown = Math.min(Math.max(page, 1), pages);
  return {
    entries: matching.slice((shown - 1) * 50, shown * 50),
    page: shown,
    pages,
    total: matching.length,
    chainIntact: !config.auditBroken,
    chainStatus: config.auditBroken
      ? 'The audit log failed its tamper check: an entry was changed at entry 3. Nothing can be changed until this is resolved.'
      : 'The audit log passed its tamper check when the app started.',
  };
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

let failure: { command: string; message: string } | null = null;

function handle(command: string, args: Args): unknown {
  calls.push(command);
  if (failure?.command === command) {
    const { message } = failure;
    failure = null;
    throw refuse('failed', message);
  }
  if (
    config.databaseHealth === 'error' &&
    command !== 'get_database_status' &&
    !command.includes('recovery_file')
  ) {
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
      if (!user || user.active === false || user.password !== request.password) {
        if (user) user.failures += 1;
        throw standard.failedLogin;
      }
      user.failures = 0;
      user.autoLockMinutes = savedAutoLock;
      signedIn = user;
      ended = false;
      return sessionInfo(user);
    }
    case 'complete_first_run_setup': {
      if (users.some((user) => user.role === 'administrator')) {
        throw refuse('failed', 'The app is already set up. Log in instead. Nothing was changed.');
      }
      if (!request.barangayName?.trim()) {
        throw refuse('failed', 'The barangay name is not valid: it is empty. Nothing was changed.');
      }
      if ((request.password ?? '').length < 8) {
        throw refuse('failed', 'The password must have at least 8 characters.');
      }
      const admin: MockUser = {
        username: request.username.trim().toLowerCase(),
        fullName: request.fullName.trim(),
        role: 'administrator',
        roleName: 'Administrator',
        password: request.password,
        mustChangePassword: false,
        failures: 0,
      };
      users.push(admin);
      profile = {
        barangayName: request.barangayName.trim(),
        municipality: request.municipality,
        province: request.province,
        region: request.region,
        address: request.address,
        contact: request.contact,
      };
      admin.autoLockMinutes = savedAutoLock;
      signedIn = admin;
      ended = false;
      return { session: sessionInfo(admin), recoveryCode: MOCK_SETUP_RECOVERY_CODE };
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
    case 'list_funds':
      guardFor('treasurer', false);
      return fundsInfo();
    case 'load_fund_template': {
      guardFor('treasurer', true);
      const added = loadTemplate();
      return { added, funds: fundsInfo() };
    }
    case 'create_fund': {
      guardFor('treasurer', true);
      const { code, name, basisPoints } = checkFund(request);
      addFund(code, name, basisPoints);
      return fundsInfo();
    }
    case 'update_fund': {
      guardFor('treasurer', true);
      const id = (args?.request as { id?: number } | undefined)?.id;
      const fund = funds.find((f) => f.id === id);
      if (!fund) {
        throw refuse('failed', 'The fund was not found. Nothing was changed.');
      }
      const { code, name, basisPoints } = checkFund(request, fund.id);
      if (code !== fund.code && fund.used) {
        throw refuse(
          'failed',
          'This fund is already used in other records, so its code cannot be changed. Nothing was changed.',
        );
      }
      Object.assign(fund, {
        code,
        name,
        setAside: `${percentText(basisPoints)}%`,
        setAsideInput: percentText(basisPoints),
      });
      return fundsInfo();
    }
    case 'set_fund_active': {
      guardFor('treasurer', true);
      const toggle = args?.request as { id?: number; active?: boolean } | undefined;
      const fund = funds.find((f) => f.id === toggle?.id);
      if (!fund) {
        throw refuse('failed', 'The fund was not found. Nothing was changed.');
      }
      fund.active = toggle?.active ?? fund.active;
      fund.status = fund.active ? 'Active' : 'Inactive';
      return fundsInfo();
    }
    case 'list_accounts':
      guardFor('treasurer', false);
      return accountsInfo(request.query ?? '');
    case 'load_account_seed':
      guardFor('treasurer', true);
      return { added: loadSeed() };
    case 'create_account': {
      guardFor('treasurer', true);
      const { code, title, accountClass } = checkAccount(request);
      addAccount(code, accountClass, title);
      return null;
    }
    case 'update_account': {
      guardFor('treasurer', true);
      const id = (args?.request as { id?: number } | undefined)?.id;
      const account = accounts.find((a) => a.id === id);
      if (!account) {
        throw refuse('failed', 'The account was not found. Nothing was changed.');
      }
      const { code, title, accountClass } = checkAccount(request, account.id);
      if ((code !== account.code || accountClass !== account.accountClass) && account.used) {
        throw refuse(
          'failed',
          'This account is already used in other records, so its code and class cannot be changed. Nothing was changed.',
        );
      }
      Object.assign(account, {
        code,
        title,
        accountClass,
        classLabel: CLASS_LABELS[accountClass],
      });
      return null;
    }
    case 'set_account_active': {
      guardFor('treasurer', true);
      const toggle = args?.request as { id?: number; active?: boolean } | undefined;
      const account = accounts.find((a) => a.id === toggle?.id);
      if (!account) {
        throw refuse('failed', 'The account was not found. Nothing was changed.');
      }
      account.active = toggle?.active ?? account.active;
      account.status = account.active ? 'Active' : 'Inactive';
      return null;
    }
    case 'list_suppliers':
      guardFor('treasurer', false);
      return suppliersInfo(request.query ?? '');
    case 'create_supplier':
      guardFor('treasurer', true);
      return saveSupplier(request, null);
    case 'update_supplier':
      guardFor('treasurer', true);
      return saveSupplier(request, (args?.request as { id: number }).id);
    case 'set_supplier_active': {
      guardFor('treasurer', true);
      const toggle = args?.request as { id: number; active: boolean };
      const supplier = suppliers.find((s) => s.id === toggle.id);
      if (!supplier) {
        throw refuse('failed', 'The supplier was not found. Nothing was changed.');
      }
      supplier.active = toggle.active;
      supplier.status = toggle.active ? 'Active' : 'Inactive';
      return null;
    }
    case 'list_or_booklets':
      guardFor('treasurer', false);
      return bookletsInfo();
    case 'create_or_booklet':
      guardFor('treasurer', true);
      return saveBooklet(request, null);
    case 'update_or_booklet':
      guardFor('treasurer', true);
      return saveBooklet(request, (args?.request as { id: number }).id);
    case 'get_receipt_form':
      guardFor('treasurer', false);
      return receiptForm();
    case 'list_receipts': {
      guardFor('treasurer', false);
      const list = args?.request as { query: string; from: string; to: string; page: number };
      return receiptsInfo(list.query, list.from, list.to, list.page);
    }
    case 'preview_receipt': {
      guardFor('treasurer', false);
      const check = args?.request as { receipt: ReceiptRequest; replaces: number | null };
      return previewOf(check.receipt, check.replaces);
    }
    case 'post_receipt': {
      guardFor('treasurer', true);
      const post = args?.request as { receipt: ReceiptRequest; allowSkipped: boolean };
      addReceipt(post.receipt, null, post.allowSkipped);
      return null;
    }
    case 'cancel_receipt': {
      guardFor('treasurer', true);
      const cancel = args?.request as { id: number; reason: string };
      endReceipt(cancel.id, cancel.reason, 'Cancelled');
      return null;
    }
    case 'cancel_unused_receipt': {
      guardFor('treasurer', true);
      const unused = args?.request as {
        bookletId: number;
        number: string;
        date: string;
        reason: string;
        allowSkipped: boolean;
      };
      const { number, skipped } = checkNumber(bookletById(unused.bookletId), unused.number, null);
      if (skipped && !unused.allowSkipped) {
        throw refuse(
          'failed',
          `This skips ${skipped}, which are not recorded yet. Nothing was changed.`,
        );
      }
      const form: ReceiptRequest = {
        bookletId: unused.bookletId,
        number: unused.number,
        date: unused.date,
        payor: '',
        paymentMode: 'cash',
        checkBank: '',
        checkNumber: '',
        checkDate: '',
        lines: [],
      };
      const id = receipts.length + 1;
      receipts.push({ id, form, number, centavos: 0, status: 'Posted', reason: '' });
      try {
        endReceipt(id, unused.reason, 'Cancelled');
      } catch (refusal) {
        receipts.pop();
        throw refusal;
      }
      return null;
    }
    case 'correct_receipt': {
      guardFor('treasurer', true);
      const fix = args?.request as {
        id: number;
        receipt: ReceiptRequest;
        reason: string;
        allowSkipped: boolean;
      };
      checkReceipt(fix.receipt, fix.id);
      endReceipt(fix.id, fix.reason, 'Replaced');
      addReceipt(fix.receipt, null, fix.allowSkipped);
      return null;
    }
    case 'get_rcd_form': {
      guardFor('treasurer', false);
      const count = unreported('').length;
      const oldest = count ? oldestUnreported() : '';
      return {
        waiting: count
          ? `${count} unreported receipts, the oldest from ${oldest}.`
          : 'Every recorded receipt is already reported.',
        ready: count > 0,
        earliest: oldest,
        latest: count ? MOCK_TODAY : '',
      };
    }
    case 'list_rcds':
      guardFor('treasurer', false);
      return rcdsInfo();
    case 'preview_rcd':
      guardFor('treasurer', false);
      return prepareRcd(request.to ?? '').preview;
    case 'get_rcd': {
      guardFor('treasurer', false);
      const rcd = rcds[(args?.request as { id: number }).id - 1]!;
      return rcdDetail(rcd);
    }
    case 'post_rcd':
      guardFor('treasurer', true);
      return postRcd(request.to ?? '');
    case 'cancel_rcd': {
      guardFor('treasurer', true);
      const cancel = args?.request as { id: number; reason: string };
      if (!cancel.reason.trim()) {
        throw refuse('failed', 'The reason is not valid: it is required. Nothing was changed.');
      }
      rcds[cancel.id - 1]!.reason = cancel.reason.trim();
      return null;
    }
    case 'list_bank_accounts':
      guardFor('treasurer', false);
      return bankAccountsInfo();
    case 'create_bank_account':
      guardFor('treasurer', true);
      return saveBankAccount(request, null);
    case 'update_bank_account':
      guardFor('treasurer', true);
      return saveBankAccount(request, (args?.request as { id: number }).id);
    case 'set_bank_account_active': {
      guardFor('treasurer', true);
      const toggle = args?.request as { id: number; active: boolean };
      bankAccounts.find((account) => account.id === toggle.id)!.active = toggle.active;
      return bankAccountsInfo();
    }
    case 'get_opening_balances':
      guardFor('treasurer', false);
      return openingInfo();
    case 'preview_opening_balances':
      guardFor('treasurer', false);
      return previewOpening(args?.request as OpeningBalancesRequest);
    case 'save_opening_balances':
      guardFor('treasurer', true);
      previewOpening(args?.request as OpeningBalancesRequest);
      opening = args?.request as OpeningBalancesRequest;
      return openingInfo();
    case 'get_deposit_form':
      guardFor('treasurer', false);
      return depositForm();
    case 'list_deposits':
      guardFor('treasurer', false);
      return depositsInfo();
    case 'preview_deposit':
      guardFor('treasurer', false);
      return previewDepositOf(args?.request as DepositRequest);
    case 'get_deposit':
      guardFor('treasurer', false);
      return depositDetail((args?.request as { id: number }).id);
    case 'post_deposit': {
      guardFor('treasurer', true);
      const deposit = args?.request as DepositRequest;
      const { items } = previewDepositOf(deposit);
      deposits.push({ id: deposits.length + 1, request: deposit, items, reason: '' });
      return depositDetail(deposits.length);
    }
    case 'cancel_deposit': {
      guardFor('treasurer', true);
      const cancel = args?.request as { id: number; reason: string };
      if (!cancel.reason.trim()) {
        throw refuse('failed', 'The reason is not valid: it is required. Nothing was changed.');
      }
      deposits[cancel.id - 1]!.reason = cancel.reason.trim();
      return null;
    }
    case 'get_bank_credit_form':
      guardFor('treasurer', false);
      return bankCreditForm();
    case 'list_bank_credits': {
      guardFor('treasurer', false);
      const { page } = args?.request as { page: number };
      const pages = Math.max(1, Math.ceil(credits.length / 50));
      const shown = credits.map((_, index) => creditDetail(index + 1).credit).reverse();
      return {
        credits: shown.slice((page - 1) * 50, page * 50),
        page,
        pages,
        total: credits.length,
      };
    }
    case 'preview_bank_credit':
      guardFor('treasurer', false);
      return previewCredit(args?.request as BankCreditRequest);
    case 'get_bank_credit':
      guardFor('treasurer', false);
      return creditDetail((args?.request as { id: number }).id);
    case 'post_bank_credit': {
      guardFor('treasurer', true);
      const credit = args?.request as BankCreditRequest;
      previewCredit(credit);
      credits.push({ request: credit, reason: '' });
      return creditDetail(credits.length);
    }
    case 'cancel_bank_credit': {
      guardFor('treasurer', true);
      const cancel = args?.request as { id: number; reason: string };
      if (!cancel.reason.trim()) {
        throw refuse('failed', 'The reason is not valid: it is required. Nothing was changed.');
      }
      credits[cancel.id - 1]!.reason = cancel.reason.trim();
      return null;
    }
    case 'get_voucher_form':
      guardFor('treasurer', false);
      return voucherForm((args?.request as { date: string }).date);
    case 'list_vouchers': {
      // Both roles read the vouchers and the check register.
      guard(false);
      const asked = args?.request as { query: string; page: number };
      return vouchersInfo(asked.query, asked.page);
    }
    case 'preview_voucher':
      guardFor('treasurer', false);
      return previewVoucherOf(args?.request as VoucherRequest);
    case 'get_voucher':
      guard(false);
      return voucherDetail(voucherById((args?.request as { id: number }).id));
    case 'post_voucher': {
      guardFor('treasurer', true);
      const voucher = args?.request as VoucherRequest;
      const { checkNumber } = previewVoucherOf(voucher);
      vouchers.push({
        id: vouchers.length + 1,
        request: voucher,
        reason: '',
        checks: [{ number: checkNumber, reason: '' }],
      });
      return voucherDetail(vouchers[vouchers.length - 1]!);
    }
    case 'cancel_voucher': {
      guardFor('treasurer', true);
      const cancel = args?.request as { id: number; reason: string };
      const voucher = voucherById(cancel.id);
      voucher.reason = reasonOf(cancel.reason);
      voucher.checks[voucher.checks.length - 1]!.reason = voucher.reason;
      return voucherDetail(voucher);
    }
    case 'replace_check': {
      guardFor('treasurer', true);
      const replace = args?.request as { id: number; checkNumber: string; reason: string };
      const voucher = voucherById(replace.id);
      const reason = reasonOf(replace.reason);
      const number = checkNumberOf(replace.checkNumber, voucher.request.bankAccountId);
      voucher.checks[voucher.checks.length - 1]!.reason = reason;
      voucher.checks.push({ number, reason: '' });
      return voucherDetail(voucher);
    }
    case 'list_checks':
      guard(false);
      return checkRegister(args?.request as ListChecksRequest);
    case 'get_cashbook_form':
      // Both roles read the cashbooks (D6 of the M3 plan).
      guard(false);
      return {
        notReady: opening
          ? ''
          : 'There is no cashbook yet. The Treasurer saves the opening balances first, on the Deposits page.',
        months: cashbookMonths(),
        accounts: bankAccounts.map(({ id }) => ({ id, label: accountLabel(id) })),
      };
    case 'get_cashbook':
      guard(false);
      return cashbook(args?.request as CashbookRequest);
    case 'list_months':
      return monthsInfo(guard(false).role);
    case 'preview_close_month':
      guardFor('treasurer', false);
      return previewClose((args?.request as { id: number }).id);
    case 'close_month': {
      guardFor('treasurer', true);
      const monthId = (args?.request as { id: number }).id;
      const { blocked } = previewClose(monthId);
      if (blocked.length) {
        throw refuse('failed', `The month was not closed: ${blocked[0]}. Nothing was changed.`);
      }
      closings.push({ monthId, names: namesNow(), reopened: '' });
      return monthsInfo('treasurer');
    }
    case 'reopen_month': {
      guardFor('administrator', true);
      const { id, reason } = args?.request as { id: number; reason: string };
      if (!reason.trim()) {
        throw refuse('failed', 'The reason is not valid: it is required. Nothing was changed.');
      }
      closings.find((c) => c.monthId === id && !c.reopened)!.reopened = reason.trim();
      return monthsInfo('administrator');
    }
    case 'get_budget_form':
      // Both roles read budgets (decision 0020).
      return budgetForm(guard(false).role);
    case 'get_budget':
      guard(false);
      return budgetInfo((args?.request as { fiscalYearId: number }).fiscalYearId);
    case 'get_saob': {
      guard(false);
      const { fiscalYearId, month } = args?.request as { fiscalYearId: number; month: number };
      return saobInfo(fiscalYearId, month);
    }
    case 'get_budget_entry':
      guard(false);
      return budgetDetail(budgetById((args?.request as { id: number }).id));
    case 'start_annual_budget':
      guardFor('treasurer', true);
      return budgetDetail(
        startBudget((args?.request as { fiscalYearId: number }).fiscalYearId, false),
      );
    case 'start_supplemental_budget':
      guardFor('treasurer', true);
      return budgetDetail(
        startBudget((args?.request as { fiscalYearId: number }).fiscalYearId, true),
      );
    case 'set_budget_item_continuing': {
      guardFor('treasurer', true);
      const { id, continuing: marked } = args?.request as { id: number; continuing: boolean };
      const { year } = budgets.find((b) => b.items.some((item) => item.id === id))!;
      const item = postedBudgetItems(year).find((i) => i.id === id)!;
      const key = `${year}:${item.accountId}:${item.fundId}`;
      if (marked) continuing.add(key);
      else continuing.delete(key);
      return null;
    }
    case 'copy_cancelled_budget': {
      guardFor('treasurer', true);
      const from = budgetById((args?.request as { id: number }).id);
      return budgetDetail(startBudget(from.year, from.supplemental, from));
    }
    case 'save_budget_ordinance': {
      guardFor('treasurer', true);
      const { id, ordinanceNumber, ordinanceDate, fundingSource } = args?.request as {
        id: number;
        fundingSource: string;
        ordinanceNumber: string;
        ordinanceDate: string;
      };
      const budget = budgetDraft(id);
      budget.number = ordinanceNumber.trim();
      budget.date = ordinanceDate;
      budget.source = fundingSource;
      return budgetDetail(budget);
    }
    case 'save_budget_item':
      guardFor('treasurer', true);
      return budgetDetail(saveBudgetItem(args?.request as SaveBudgetItemRequest));
    case 'remove_budget_item': {
      guardFor('treasurer', true);
      const { id, itemId } = args?.request as { id: number; itemId: number };
      const budget = budgetDraft(id);
      budget.items = budget.items.filter((item) => item.id !== itemId);
      return budgetDetail(budget);
    }
    case 'discard_budget_draft': {
      guardFor('treasurer', true);
      const draft = budgetDraft((args?.request as { id: number }).id);
      budgets = budgets.filter((budget) => budget !== draft);
      return null;
    }
    case 'preview_budget':
      guardFor('treasurer', false);
      return budgetDetail(checkBudget((args?.request as { id: number }).id));
    case 'post_budget': {
      guardFor('treasurer', true);
      const budget = checkBudget((args?.request as { id: number }).id);
      budget.status = 'Posted';
      return budgetDetail(budget);
    }
    case 'cancel_budget': {
      guardFor('treasurer', true);
      const { id, reason } = args?.request as { id: number; reason: string };
      if (!reason.trim()) {
        throw refuse('failed', 'The reason is not valid: it is required. Nothing was changed.');
      }
      const budget = budgetById(id);
      budget.status = 'Cancelled';
      budget.reason = reason.trim();
      return budgetDetail(budget);
    }
    case 'list_users':
      guardFor('administrator', false);
      return usersInfo(signedIn!);
    case 'create_user': {
      guardFor('administrator', true);
      const name = roleName(request.role ?? '');
      const username = (request.username ?? '').trim();
      if (!username || !(request.fullName ?? '').trim()) {
        throw refuse('failed', 'The username is not valid: it is empty.');
      }
      if (users.some((user) => user.username.toLowerCase() === username.toLowerCase())) {
        throw refuse('failed', 'This username is already used. Choose another one.');
      }
      const user: MockUser = {
        username,
        fullName: request.fullName.trim(),
        role: request.role,
        roleName: name,
        password: MOCK_TEMPORARY_PASSWORD,
        mustChangePassword: true,
        failures: 0,
      };
      users.push(user);
      return changeResult(signedIn!, user, true, request.role === 'administrator');
    }
    case 'change_user_role': {
      guardFor('administrator', true);
      const change = args?.request as { id?: number; role?: string } | undefined;
      const name = roleName(change?.role ?? '');
      const user = userById(change?.id);
      const becomesAdmin = change?.role === 'administrator' && user.role !== 'administrator';
      user.role = change?.role ?? user.role;
      user.roleName = name;
      return changeResult(signedIn!, user, false, becomesAdmin);
    }
    case 'reset_user_password': {
      guardFor('administrator', true);
      const user = userById((args?.request as { id?: number } | undefined)?.id);
      if (user.role === 'administrator' || user === signedIn || user.active === false) {
        throw refuse('failed', 'This password cannot be reset here. Nothing was changed.');
      }
      user.password = MOCK_TEMPORARY_PASSWORD;
      user.mustChangePassword = true;
      user.failures = 0;
      return changeResult(signedIn!, user, true, false);
    }
    case 'deactivate_user': {
      guardFor('administrator', true);
      const user = userById((args?.request as { id?: number } | undefined)?.id);
      user.active = false;
      return usersInfo(signedIn!);
    }
    case 'list_audit_log': {
      const user = guard(false);
      if (user.role !== 'administrator' && user.role !== 'treasurer') {
        throw refuse('permissionDenied', 'Your role does not allow this.');
      }
      const list = args?.request as { from?: string; to?: string; page?: number } | undefined;
      return auditLogInfo(list?.from ?? '', list?.to ?? '', list?.page ?? 1);
    }
    case 'get_backup_info':
      guard(false);
      return backupInfo();
    case 'choose_backup_folder':
      guard(false);
      // As if the user picked a USB drive; `backupPickCancelled` closes the window instead.
      if (!config.backupPickCancelled) backupFolder = 'E:\\Backups';
      return backupInfo();
    case 'create_backup': {
      guard(false);
      if (!backupFolder) throw refuse('failed', 'Choose a folder for the backup first.');
      if ([...(request.password ?? '')].length < MIN_BACKUP_PASSWORD_CHARS) {
        throw refuse('failed', 'The password must be at least 12 characters long.');
      }
      lastBackup = 'Friday, 18 December 2026, 4:30 PM';
      return {
        fileName: 'BarangayTreasurer-backup-2026-12-18-163000.btdbak',
        info: backupInfo(),
      };
    }
    case 'choose_restore_file':
    case 'choose_recovery_file':
      restoreGuard(command === 'choose_restore_file');
      if (!config.backupPickCancelled) restoreFile = RESTORE_FILE;
      return { file: restoreFile };
    case 'check_restore_file':
    case 'check_recovery_file':
      restoreGuard(command === 'check_restore_file');
      if (request.password !== 'synthetic-backup-phrase') {
        throw refuse(
          'failed',
          'Nothing was restored: the backup password is wrong, or the backup file is damaged. The records on this computer were not changed.',
        );
      }
      restoreChecked = true;
      return {
        fileName: 'BarangayTreasurer-backup-2026-12-17-090000.btdbak',
        barangayName: 'Barangay Synthetic',
        place: 'Sample City, Sample Province',
        newestRecord: 'Thursday, 17 December 2026, 9:00 AM',
        upgraded: false,
        keptIn: KEPT_FOLDER,
      };
    case 'restore_backup':
    case 'restore_recovery_file': {
      restoreGuard(command === 'restore_backup');
      const confirmed = (args?.request as { confirmed?: boolean } | undefined)?.confirmed;
      if (!restoreChecked || !confirmed) {
        throw refuse('failed', 'Check the backup file first. Nothing was changed.');
      }
      restoreChecked = false;
      config.databaseHealth = 'ready';
      signedIn = null;
      if (users.length === 0) {
        users.push({
          username: 'admin',
          fullName: 'Ana Administrator',
          role: 'administrator',
          roleName: 'Administrator',
          password: 'synthetic-admin-pass',
          mustChangePassword: false,
          failures: 0,
        });
      }
      return { kept: `${KEPT_FOLDER}\\treasurer-v0007-20261218T083000Z.db` };
    }
    case 'get_about':
      guard(false);
      return {
        appName: 'Barangay Treasurer Dashboard',
        version: '0.1.0',
        license: 'Development license, not for sale.',
        offline:
          'Works fully offline. Your records stay encrypted on this computer, and nothing is sent over the internet.',
      };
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
  failNext(command, message) {
    failure = { command, message };
  },
  notifyDataChanged,
  marker: TEST_ONLY_MARKER,
};
