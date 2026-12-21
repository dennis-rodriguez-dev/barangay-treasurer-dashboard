# Commercial licensing infrastructure

**Status: Deferred Until Commercial Release** (the infrastructure below). The product requirements in the next section are approved.

## Approved Product Requirement - Implementation Deferred Until M10

The owner approved these on 2026-12-19. Milestone 10 (Milestone 9 before the [2026-12-21 roadmap](../milestones/roadmap.md)) implements them. Until then, nothing adds production activation, hardware binding or licensing screens. The development licensing in [decision 0007](../dev/decisions/0007-feature-registry-entitlements-and-command-guard.md) stays as it is, and development licenses stay separate from commercial ones.

1. **One-time purchase.** There is no monthly or annual subscription, and no recurring payment is ever needed to keep the purchased software working. A license is perpetual unless the purchase agreement says otherwise.
2. **Unique license per installation.** Each customer receives its own license. The license identifies a unique license ID, the customer or barangay, the authorized computer, the edition and the validity. It can't be reused on other computers.
3. **One authorized computer.** The standard license authorizes one computer. Each additional computer needs its own license, unless the purchase agreement includes it.
4. **Offline activation and verification.** Activation works with no internet connection: the app shows a request code, and the vendor returns an activation code. After activation, the license is stored locally and checked locally at every start. Normal use needs no connection and no repeated activation.
5. **License required for commercial use.** Production builds behave as follows:

   | State | Behaviour |
   | --- | --- |
   | No license | Activation screen |
   | Valid license | Normal use |
   | Invalid license | Valid activation required |
   | License for another computer | Activation refused |
   | Already activated | Keeps working offline |

   A license problem never permanently prevents the customer from recovering or exporting existing financial records. M10's decision record sets exactly which read-only access remains, for example viewing, backup and Excel export with no posting.
6. **Transfer and recovery.** This is a documented process and isn't implemented yet. It covers computer replacement, hardware failure, Windows reinstallation, license reissuance and authorized transfer, and each case follows the same steps:
   1. Confirm the customer's identity against the issuance record.
   2. Get a new request code from the new or reinstalled computer.
   3. Issue a new license for that computer under the same license ID, with a new issue number.
   4. Record the reason in the issuance log.
   5. Where the old computer still works, get written confirmation that it is no longer used.

   Fully offline licensing can't switch off an old computer remotely, so the issuance log and the purchase agreement carry that control.
7. **Security.** Licenses are cryptographically signed with Ed25519, as in Milestone 1. The app holds only the public verification key. The private signing key is never in the app, the repository or CI. Validation never relies on editable local configuration alone: the signature, the computer binding and the license fields are checked together, and neither the database `license` table nor `feature_config` can grant anything by itself.

The update policy, meaning which updates and upgrades a purchase includes, is not decided yet. M10 decides it, within requirement 1.

## What it is

Everything needed to *sell and issue* licenses: a customer register, pricing and editions, the vendor-side license issuer tool used in production, offline activation codes, payments, and license reissuance.

## Why the procedure exists

- Each barangay must receive a license bound to its PSGC code and PC, and tied to what it paid for (edition and any add-ons).
- The private signing key must be protected, because anyone holding it can create unlimited licenses.
- Records of who holds which license are needed for support, reissuance and audits.

## What is NOT deferred (built in the MVP, free)

- License **verification** inside the app (Ed25519 signature check, PC fingerprint, read-only fallback), built in Milestone 10.
- The **feature registry and entitlement check**, built in Milestone 1 with a development license.
- A simple local **development issuer** command that signs test licenses with a development key.

## Industry-standard procedure (when triggered)

1. **Key ceremony:** generate the production Ed25519 key pair on an offline machine; keep two encrypted offline copies in separate places; embed only the public key in production builds; never put the private key in the repository or CI.
2. Finalise editions and pricing (Standard in 1.0; add-ons later).
3. Build or finish the vendor issuer tool: customer record, generate license, decode offline request code, generate activation code, issuance log.
4. Use offline activation only (request code and activation code), which needs no server.
5. Define the update policy: which updates and upgrades a purchase includes. No recurring payment may ever be needed to keep a license working (requirement 1).
6. Write the support procedure for transfer and recovery (requirement 6), including identity checks before giving out codes.

## Interim approach during MVP development

- A **development** key pair, made with `cargo run -p treasurer-core --example dev_license -- new-key <folder>` (free). The issuer refuses a folder inside the repository and never overwrites a key; keep the folder outside it (for example `%USERPROFILE%\.barangay-treasurer-dev\`), with `*.key` in `.gitignore` as a safety net. The key built into M1 was generated for the M1-07 + M1-08 pull request and its private key deleted ([decision 0007](../dev/decisions/0007-feature-registry-entitlements-and-command-guard.md)).
- Every build until Milestone 10, including test installers, embeds the development public key and one signed Standard **development** license. The app refuses any license that says it is commercial. Production keys are never generated until this item is un-deferred, and M10 replaces the development key and license before any release.
- Offline activation (request code and activation code) is the only activation path in the MVP. It needs no server.

## Trigger to un-defer

The first paid customer.
