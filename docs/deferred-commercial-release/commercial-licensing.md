# Commercial licensing infrastructure

**Status: Deferred Until Commercial Release**

## What it is

Everything needed to *sell and issue* licenses: a customer register, pricing and editions, the vendor-side license issuer tool used in production, online activation, payments and renewals.

## Why the procedure exists

- Each barangay must receive a license bound to its PSGC code and PC, and tied to what it paid for (edition, add-ons, updates-until date).
- The private signing key must be protected, because anyone holding it can create unlimited licenses.
- Records of who holds which license are needed for support, renewals and audits.

## What is NOT deferred (built in the MVP, free)

- License **verification** inside the app (Ed25519 signature check, PC fingerprint, read-only fallback), built in Milestone 9.
- The **feature registry and entitlement check**, built in Milestone 1 with a development license.
- A simple local **development issuer** command that signs test licenses with a development key.

## Industry-standard procedure (when triggered)

1. **Key ceremony:** generate the production Ed25519 key pair on an offline machine; keep two encrypted offline copies in separate places; embed only the public key in production builds; never put the private key in the repository or CI.
2. Finalise editions and pricing (Standard in 1.0; add-ons later).
3. Build or finish the vendor issuer tool: customer record, generate license, decode offline request code, generate activation code, issuance log.
4. Decide on online activation: either none (offline request and activation codes only, which costs nothing) or a small activation endpoint later.
5. Define renewal of the updates-until date (yearly support subscription).
6. Write the support procedure for re-activation after hardware changes, including identity checks before giving out codes.

## Interim approach during MVP development

- A **development** key pair, made with `cargo run -p treasurer-core --example dev_license -- new-key <folder>` (free). The issuer refuses a folder inside the repository and never overwrites a key; keep the folder outside it (for example `%USERPROFILE%\.barangay-treasurer-dev\`), with `*.key` in `.gitignore` as a safety net. The key built into M1 was generated for the M1-07 + M1-08 pull request and its private key deleted ([decision 0007](../dev/decisions/0007-feature-registry-entitlements-and-command-guard.md)).
- Every build until Milestone 9, including test installers, embeds the development public key and one signed Standard **development** license. The app refuses any license that says it is commercial. Production keys are never generated until this item is un-deferred, and M9 replaces the development key and license before any release.
- Offline activation (request code and activation code) is the only activation path in the MVP. It needs no server.

## Trigger to un-defer

The first paid customer.
