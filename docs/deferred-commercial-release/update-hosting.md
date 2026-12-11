# Commercial update hosting and domain

**Status: Deferred Until Commercial Release**

## What it is

A permanent, reliable place on the internet that serves the update feed (a small JSON file listing the latest version and its signature) and the signed update packages, plus a domain for the feed and a support email address.

## Why the procedure exists

- The update feed URL is built into every installed copy. If it changes or disappears, installed copies stop finding updates.
- Hosting must stay available for years, serve files over HTTPS, and allow a release to be withdrawn quickly.
- A business domain and email look trustworthy to government customers.

## What is NOT deferred (built in the MVP, free)

- Signed update **verification** and installation with Tauri's updater plugin, using a development updater key.
- **"Install update from file"**, which works fully offline from a USB drive. This is the primary update path for offline barangays anyway.
- Automatic pre-update backup and rollback.

## Industry-standard procedure (when triggered)

1. Buy a domain (for example a `.ph` or `.com` domain) and set up a support email.
2. Choose hosting for static files. Free or low-cost options include GitHub Releases on a public "releases" repository, GitHub Pages, or object storage with a CDN.
3. Use a permanent feed URL such as `https://updates.<domain>/stable/latest.json`, and a separate `pilot` channel.
4. Generate the **production** updater key pair during the key ceremony and keep the private key offline.
5. Add publishing to the release process: build, sign, upload the package, update the feed, verify with a test PC.
6. Document how to withdraw a bad release (replace the feed file with the previous version).

## Interim approach during MVP development

- The update feed URL is a build-profile setting, left empty in development builds, so the app skips online checks.
- Test updates with the "Install update from file" path and locally built signed packages.
- Optionally test the online path against a local static web server.

## Trigger to un-defer

Before the first installation on a PC you do not control.
