// Fails if the UI test stand-in for the Rust commands (src/test-support/) reached the app build.
// Run after `npm run build`. It is loaded only in `vite --mode e2e`.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const MARKER = 'btd-test-only-mock-commands';

function files(folder) {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory() ? files(join(folder, entry.name)) : [join(folder, entry.name)],
  );
}

const found = files('dist').filter((file) => readFileSync(file, 'latin1').includes(MARKER));
if (found.length > 0) {
  console.error(`FAIL: the UI test stand-in is in the app build: ${found.join(', ')}`);
  process.exit(1);
}
process.stdout.write('PASS: the app build contains no UI test code.\n');
