# Project identity

These values are referenced by the installer, the app data folder, the update feed and future certificates. Items marked **permanent** must not change after the first installation outside the developer's PC.

| Item | Value | Permanent? | Notes |
| --- | --- | --- | --- |
| Product name | Barangay Treasurer Dashboard (working name) | No | Can be rebranded before 1.0 |
| Publisher | Dennis Rodriguez (individual developer) | Until business registration | Must match the code-signing certificate later |
| GitHub account | dennis-rodriguez-dev (personal account, no organization) | No | |
| Repository | barangay-treasurer-dashboard | No | |
| Tauri app identifier | `ph.dennisrodriguez.barangaytreasurer` (set in M1-00) | **Yes** | Never change after the first installation outside the developer's PC: it decides the app data folder, the installer identity and update matching |
| Update feed domain | Not yet | Yes, once released | Deferred, see [update-hosting.md](../deferred-commercial-release/update-hosting.md) |
