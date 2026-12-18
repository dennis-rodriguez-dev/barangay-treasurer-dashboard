/**
 * Advisory password strength meter (decision 0006, rule 4). It only guides the user: the rule
 * that decides is in Rust (8 to 128 characters, no complexity rules), and its message is shown
 * if a password is refused. Long, easy-to-remember phrases score well on purpose.
 */

export const MIN_PASSWORD_CHARS = 8;
export const MAX_PASSWORD_CHARS = 128;

export type StrengthLevel = 0 | 1 | 2 | 3 | 4;

export interface Strength {
  level: StrengthLevel;
  label: string;
  hint: string;
}

/** A short list of passwords people often choose; any of these is weak whatever its length. */
const COMMON = new Set([
  'password',
  'password1',
  'password123',
  'passw0rd',
  '12345678',
  '123456789',
  '1234567890',
  '87654321',
  'qwertyui',
  'qwerty123',
  'iloveyou',
  'abcd1234',
  'abc12345',
  'admin123',
  'administrator',
  'welcome1',
  'letmein1',
  'barangay',
  'barangay1',
  'barangay123',
  'treasurer',
  'treasurer1',
  'pilipinas',
  'philippines',
  'mabuhay1',
]);

function characterCount(password: string): number {
  return [...password].length;
}

/** True if the password is one repeated character or a simple run such as "abcdefgh". */
function isPattern(password: string): boolean {
  const chars = [...password.toLowerCase()];
  if (chars.every((c) => c === chars[0])) {
    return true;
  }
  const codes = chars.map((c) => c.codePointAt(0) ?? 0);
  const step = (codes[1] ?? 0) - (codes[0] ?? 0);
  return (
    Math.abs(step) === 1 && codes.every((code, i) => i === 0 || code - (codes[i - 1] ?? 0) === step)
  );
}

function varietyOf(password: string): number {
  return [/[a-z]/, /[A-Z]/, /[0-9]/, /[^A-Za-z0-9]/].filter((pattern) => pattern.test(password))
    .length;
}

/** How strong `password` looks. */
export function passwordStrength(password: string): Strength {
  const length = characterCount(password);
  if (length === 0) {
    return { level: 0, label: '', hint: `Use at least ${MIN_PASSWORD_CHARS} characters.` };
  }
  if (length < MIN_PASSWORD_CHARS) {
    return {
      level: 0,
      label: 'Too short',
      hint: `Use at least ${MIN_PASSWORD_CHARS} characters.`,
    };
  }
  if (length > MAX_PASSWORD_CHARS) {
    return {
      level: 0,
      label: 'Too long',
      hint: `Use at most ${MAX_PASSWORD_CHARS} characters.`,
    };
  }
  if (COMMON.has(password.toLowerCase()) || isPattern(password)) {
    return {
      level: 1,
      label: 'Weak',
      hint: 'This password is easy to guess. Try a few unrelated words.',
    };
  }
  let score = 1;
  if (length >= 12) score += 1;
  if (length >= 16) score += 1;
  if (varietyOf(password) >= 3) score += 1;
  const level = Math.min(score, 4) as StrengthLevel;
  const labels = { 1: 'Weak', 2: 'Fair', 3: 'Good', 4: 'Strong' } as const;
  const hints = {
    1: 'Longer is better. Try a phrase of three or four words.',
    2: 'Fine. A longer phrase would be stronger.',
    3: 'Good password.',
    4: 'Strong password.',
  } as const;
  return {
    level,
    label: labels[level as 1 | 2 | 3 | 4],
    hint: hints[level as 1 | 2 | 3 | 4],
  };
}
