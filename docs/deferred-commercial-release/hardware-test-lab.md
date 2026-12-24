# Hardware test lab

**Status: Deferred Until Commercial Release**

## What it is

Dedicated test PCs that match customer hardware: a 4 GB RAM Windows 10 22H2 PC with a hard disk, an 8 GB Windows 11 PC, a USB drive and a printer.

## Why the procedure exists

Developer PCs are much faster than barangay PCs. Performance targets (start under 5 seconds, idle memory under 150 MB) are only meaningful on representative hardware.

## Industry-standard procedure (when triggered)

1. Source an older low-spec PC (second-hand is fine) and a current Windows 11 PC.
2. Install clean Windows with no developer tools.
3. Run the performance and installer checklist on every release candidate. Include the Argon2id timing on the low-spec PC and decide whether to raise the passes ([decision 0006](../dev/decisions/0006-authentication-sessions-and-roles.md)).

## Interim approach during MVP development

- Measure on your own PC with Windows Task Manager (memory of all app processes, including the WebView2 processes).
- If your Windows edition includes Hyper-V (Pro, Education or Enterprise), create a free virtual machine limited to 2 CPU cores and 4 GB RAM with a Windows evaluation image to approximate a barangay PC.
- Keep a simple performance log in `docs/dev/performance-log.md` per milestone.

## Trigger to un-defer

Release candidate testing before 1.0.
