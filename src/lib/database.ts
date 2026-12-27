import { invoke } from '@tauri-apps/api/core';

/** Overall result of opening the encrypted database at startup. */
export type DatabaseHealth = 'ready' | 'integrityProblem' | 'error';

/** State of the audit log's tamper check (hash chain) at startup. */
export type AuditState = 'notChecked' | 'intact' | 'broken';

/** Result of the audit log tamper check, run at every start after the integrity check and upgrade. */
export interface AuditSummary {
  state: AuditState;
  /** Number of audit entries read. */
  entries: number | null;
  /** Time taken by the check. */
  checkMicroseconds: number | null;
  /** Plain-language description of the problem, or why it was not checked. */
  problem: string | null;
}

/** Startup database status (including the schema upgrade), as returned by the Rust command `get_database_status`. */
export interface DatabaseStatus {
  health: DatabaseHealth;
  /** Plain-language message for the user. */
  message: string;
  /** True if a new, empty database was created on this start. */
  created: boolean;
  /** Time to read the key, unlock and configure the database. */
  openMicroseconds: number | null;
  /** Time taken by the startup integrity check. */
  checkMicroseconds: number | null;
  /** Number of problems the integrity check found. */
  problemCount: number;
  /** Schema version of the open database, if it was read. */
  schemaVersion: number | null;
  /** Version before this start's upgrade, if an upgrade ran. */
  upgradedFrom: number | null;
  /** Where the verified safety copy taken before the upgrade was saved. */
  safetyCopy: string | null;
  /** Result of the audit log tamper check. */
  audit: AuditSummary;
  /** Disposable development profile in use (debug builds only), or null for the real database. */
  devProfile: string | null;
  /**
   * Plain-language warning if the stored copy of the role permission matrix differs from the one
   * built into the app, or null. Decisions always use the built-in matrix.
   */
  roleMatrixProblem: string | null;
  /** True while no Administrator exists, so the first-run setup wizard runs (M1-14). */
  setupNeeded: boolean;
  /**
   * True if a backup can be restored without a login: during first-run setup, or when the
   * database is missing or cannot be unlocked (M4-06). Rust checks it again for every step.
   */
  restoreOffered: boolean;
}

/** Asks the Rust core how opening the database went. */
export function getDatabaseStatus(): Promise<DatabaseStatus> {
  return invoke<DatabaseStatus>('get_database_status');
}

/** Formats a duration in microseconds as milliseconds, for example "0.4 ms". */
export function formatMilliseconds(microseconds: number | null): string {
  if (microseconds === null) {
    return 'not measured';
  }
  return `${(microseconds / 1000).toFixed(1)} ms`;
}
