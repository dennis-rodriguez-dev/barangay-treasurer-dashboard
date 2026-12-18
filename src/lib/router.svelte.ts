/**
 * A small hash router for the signed-in shell: `#/dashboard`, `#/change-password`. Only pages
 * in the session's menu (decided in Rust) and the account pages below can be opened; anything
 * else shows "This page isn't available". This is a convenience: every command behind a page is
 * still checked by the Rust command guard.
 */

/** Pages every signed-in user has, outside the menu. */
export const ACCOUNT_PAGES = ['change-password'] as const;

/** The page key in `#/key`, or '' when the address holds no page. */
function readHash(): string {
  const hash = window.location.hash;
  return hash.startsWith('#/') ? hash.slice(2) : '';
}

class Router {
  /** The page key in the address, or '' for none. */
  current = $state(readHash());

  constructor() {
    window.addEventListener('hashchange', () => {
      this.current = readHash();
    });
  }

  /** Opens a page. */
  go(key: string): void {
    if (readHash() === key) {
      this.current = key;
      return;
    }
    window.location.hash = `#/${key}`;
  }
}

/** The one router. */
export const router = new Router();
