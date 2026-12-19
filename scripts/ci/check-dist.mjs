// Fails if development-only code reached the app build: the UI test stand-in for the Rust
// commands (src/test-support/, loaded only in `vite --mode e2e`) or the component gallery
// and the sample dashboard widget (both loaded only in development builds). Run after `npm run build`.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const MARKERS = [
  'btd-test-only-mock-commands',
  'btd-dev-only-component-gallery',
  'btd-dev-only-sample-widget',
];

function files(folder) {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory() ? files(join(folder, entry.name)) : [join(folder, entry.name)],
  );
}

const found = files('dist').flatMap((file) => {
  const text = readFileSync(file, 'latin1');
  return MARKERS.filter((marker) => text.includes(marker)).map((marker) => `${file} (${marker})`);
});
if (found.length > 0) {
  console.error(`FAIL: development-only code is in the app build: ${found.join(', ')}`);
  process.exit(1);
}
process.stdout.write('PASS: the app build contains no UI test or development-only code.\n');
