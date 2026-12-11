# Code signing

**Status: Deferred Until Commercial Release**

## What it is

Digitally signing the installer and app executables with a certificate issued by a trusted certificate authority (CA), so Windows can verify who published the file and that it has not been changed.

## Why the procedure exists

- Unsigned installers trigger Microsoft Defender SmartScreen ("Windows protected your PC") and are often blocked or quarantined by antivirus. Non-technical barangay staff will stop at that warning.
- The signature proves the installer was not tampered with between the vendor and the PC.
- Government IT staff and auditors increasingly expect signed software.

## Industry-standard procedure (when triggered)

1. Complete business registration first. CAs validate the legal organization (OV certificates) or require an individual identity validation where they offer individual certificates.
2. Choose a delivery method. Since 2023, CA/Browser Forum rules require the private key to be kept on a hardware security module: either a USB hardware token shipped by the CA, or a cloud signing service.
3. Buy an OV code-signing certificate from a CA (for example DigiCert, Sectigo or SSL.com resellers), or use a cloud signing service if eligible.
4. Pass the CA's validation (documents, phone callback). This typically takes 1 to 3 weeks.
5. Add a signing step to the release build only (never on every developer build), using `signtool` or the cloud service's tool. Configure Tauri's Windows signing settings to call it.
6. Timestamp every signature with the CA's timestamp server, so signatures stay valid after the certificate expires.
7. Store the token or cloud credentials securely; renew before expiry; record the expiry date in the release checklist.

## Interim approach during MVP development

- Build unsigned installers. On your own PC, choose "More info → Run anyway" if SmartScreen appears.
- Keep the release pipeline structured so signing is one added step later (a placeholder step that is skipped when no certificate is configured).
- **Not deferred:** update packages are still signed with Tauri's free updater key (development key), and licenses with a free Ed25519 development key. These are separate from Windows code signing and cost nothing.

## Trigger to un-defer

Before installing on any PC you do not personally control, including a pilot barangay.
