import {
  changePassword as changePasswordCommand,
  completeFirstRunSetup,
  type CompleteSetupRequest,
  getSession,
  isCommandError,
  lock as lockCommand,
  login as loginCommand,
  logout as logoutCommand,
  recordActivity,
  type SessionInfo,
} from './api/commands';
import { getDatabaseStatus, type DatabaseStatus } from './database';
import { router } from './router.svelte';

/**
 * Which screen the app shows. Every rule (who may log in, what a role may see, when the session
 * ends) is decided in Rust; this only follows what the commands return.
 */
export type Phase =
  | 'starting'
  | 'databaseError'
  | 'setup'
  | 'login'
  | 'forgotPassword'
  | 'changePassword'
  | 'shell'
  | 'locked';

/** How often the shell checks whether the session has ended. Reading it is not activity. */
export const SESSION_CHECK_MS = 30_000;

/** Real input postpones the auto-lock at most this often (decision 0008). */
export const ACTIVITY_INTERVAL_MS = 60_000;

/** Who was signed in when the screen locked: the Lock screen unlocks this user. */
export interface LockedUser {
  username: string;
  fullName: string;
}

/** A user-facing message from a refused or failed command. */
export function messageOf(error: unknown): string {
  if (isCommandError(error)) {
    return error.message;
  }
  return 'Something went wrong. Nothing was changed.';
}

class AppSession {
  phase = $state<Phase>('starting');
  /** The signed-in session, or null. */
  info = $state<SessionInfo | null>(null);
  /** The startup database status, or null in a plain browser. */
  database = $state<DatabaseStatus | null>(null);
  /** Set while the Lock screen is shown. */
  lockedUser = $state<LockedUser | null>(null);
  /** Why the screen locked, shown on the Lock screen. */
  lockReason = $state('');
  /** What the Login screen tells the user after a restore. */
  notice = $state('');

  #lastActivity = 0;
  #timer: ReturnType<typeof setInterval> | undefined;

  /** Reads the startup status, then shows the Login screen or the database error. */
  async start(): Promise<void> {
    await this.#readDatabase();
    window.addEventListener('keydown', () => this.noteInput(), { capture: true });
    window.addEventListener('pointerdown', () => this.noteInput(), { capture: true });
    window.addEventListener('focus', () => void this.refresh());
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState === 'visible') {
        void this.refresh();
      }
    });
  }

  async #readDatabase(): Promise<void> {
    try {
      this.database = await getDatabaseStatus();
    } catch {
      this.database = null;
    }
    this.phase =
      this.database?.health === 'error'
        ? 'databaseError'
        : this.database?.setupNeeded
          ? 'setup'
          : 'login';
  }

  /**
   * After a restore: Rust ended the session and opened the restored database, so its status is
   * read again and everyone logs in again. `kept` is where the replaced records are.
   */
  async restored(kept: string | null): Promise<void> {
    this.#toLogin();
    await this.#readDatabase();
    this.notice =
      'The backup was restored. Log in with a username and password from the time of the backup.' +
      (kept ? ` The records that were replaced are kept in ${kept}.` : '');
  }

  /** Logs in. Rejects with the command's message; the caller clears the password field. */
  async login(username: string, password: string): Promise<void> {
    try {
      this.#signedIn(await loginCommand({ username, password }));
    } catch (error) {
      if (isCommandError(error) && error.kind === 'databaseUnavailable') {
        this.phase = 'databaseError';
      }
      throw error;
    }
  }

  /**
   * First-run setup (M1-14): saves the profile and creates the first Administrator in Rust, then
   * keeps the wizard open, signed in, for the recovery code and the Treasurer account. Returns
   * the recovery code to print. Rejects with the command's message.
   */
  async completeSetup(request: CompleteSetupRequest): Promise<string> {
    const response = await completeFirstRunSetup(request);
    this.#signedIn(response.session, 'setup');
    return response.recoveryCode;
  }

  /** Leaves the wizard for the app. */
  finishSetup(): void {
    if (this.info) {
      this.phase = this.info.mustChangePassword ? 'changePassword' : 'shell';
    } else {
      this.#toLogin();
    }
  }

  /** Unlocks: a new login of the user who was signed in (decision 0006, rule 10). */
  async unlock(password: string): Promise<void> {
    const user = this.lockedUser;
    if (!user) {
      this.phase = 'login';
      return;
    }
    await this.login(user.username, password);
  }

  /** The lock button. */
  async lock(): Promise<void> {
    const info = this.info;
    try {
      await lockCommand();
    } catch (error) {
      if (!this.#endedError(error)) {
        throw error;
      }
    }
    this.#toLocked(info, 'Locked. Enter your password to continue.');
  }

  /** Logs out and shows the Login screen. */
  async logout(): Promise<void> {
    try {
      await logoutCommand();
    } catch (error) {
      if (!this.#endedError(error)) {
        throw error;
      }
    }
    this.#toLogin();
  }

  /** Changes the signed-in user's password, then reloads the session. */
  async changePassword(currentPassword: string, newPassword: string): Promise<void> {
    try {
      await changePasswordCommand({ currentPassword, newPassword });
    } catch (error) {
      this.handle(error);
      throw error;
    }
    await this.refresh();
  }

  /** Shows the Login screen, for "Sign in as someone else" and "Back to log in". */
  showLogin(): void {
    this.#toLogin();
  }

  showForgotPassword(): void {
    this.phase = 'forgotPassword';
  }

  /** Re-reads the session; locks the screen if it has ended. Never counts as activity. */
  async refresh(): Promise<void> {
    if (!this.info) {
      return;
    }
    try {
      const info = await getSession();
      if (!this.info) {
        return;
      }
      this.info = info;
      // The setup wizard stays open until its Finish step.
      if (this.phase === 'shell' || this.phase === 'changePassword') {
        this.phase = info.mustChangePassword ? 'changePassword' : 'shell';
      }
    } catch (error) {
      this.handle(error);
    }
  }

  /**
   * Handles any command error while signed in: an ended session locks the screen and discards
   * the page. Returns true if it did.
   */
  handle(error: unknown): boolean {
    if (this.info && this.#endedError(error)) {
      const minutes = this.info.autoLockMinutes;
      this.#toLocked(
        this.info,
        `Locked after ${minutes} minute${minutes === 1 ? '' : 's'} without activity.`,
      );
      return true;
    }
    return false;
  }

  /** Real keyboard or mouse input: postpones the auto-lock, at most once a minute. */
  noteInput(): void {
    if (
      !this.info ||
      (this.phase !== 'shell' && this.phase !== 'changePassword' && this.phase !== 'setup')
    ) {
      return;
    }
    const now = Date.now();
    if (now - this.#lastActivity < ACTIVITY_INTERVAL_MS) {
      return;
    }
    this.#lastActivity = now;
    recordActivity().catch((error: unknown) => this.handle(error));
  }

  #endedError(error: unknown): boolean {
    return isCommandError(error) && (error.kind === 'sessionEnded' || error.kind === 'notSignedIn');
  }

  #signedIn(info: SessionInfo, phase?: Phase): void {
    router.reset();
    this.info = info;
    this.lockedUser = null;
    this.lockReason = '';
    this.notice = '';
    this.#lastActivity = Date.now();
    this.phase = phase ?? (info.mustChangePassword ? 'changePassword' : 'shell');
    this.#stopTimer();
    this.#timer = setInterval(() => void this.refresh(), SESSION_CHECK_MS);
  }

  #toLocked(info: SessionInfo | null, reason: string): void {
    this.#stopTimer();
    this.info = null;
    if (!info) {
      this.#toLogin();
      return;
    }
    this.lockedUser = { username: info.user.username, fullName: info.user.fullName };
    this.lockReason = reason;
    this.phase = 'locked';
  }

  #toLogin(): void {
    this.#stopTimer();
    router.reset();
    this.info = null;
    this.lockedUser = null;
    this.lockReason = '';
    this.phase = this.database?.health === 'error' ? 'databaseError' : 'login';
  }

  #stopTimer(): void {
    if (this.#timer !== undefined) {
      clearInterval(this.#timer);
      this.#timer = undefined;
    }
  }
}

/** The one app session. */
export const session = new AppSession();
