# Deferred Until Commercial Release

The project is built by one independent developer, working towards a working MVP first, in the personal repository `dennis-rodriguez-dev/barangay-treasurer-dashboard`. The items below are industry-standard steps for selling desktop software to government offices. They are written down here so that nothing is forgotten. They are **not required before development** and do **not block** any milestone.

Every document in this folder has the same parts:

- **Status**: always `Deferred Until Commercial Release` until the trigger is met
- **What it is** and **why the procedure exists**
- **Industry-standard procedure**: the steps to follow when the time comes
- **Interim approach during MVP development**: what we do instead right now, for free
- **Trigger to un-defer**: the event that makes it necessary

| Deferred item | File | Blocks MVP development? | Needed before |
| --- | --- | --- | --- |
| Business registration | [business-registration.md](business-registration.md) | No | Signing a contract with, or invoicing, any barangay |
| Code-signing certificate | [code-signing.md](code-signing.md) | No | Installing on any PC outside the developer's own |
| Legal review | [legal-review-and-eula.md](legal-review-and-eula.md) | No | First real customer data |
| EULA | [legal-review-and-eula.md](legal-review-and-eula.md) | No | First installation outside the developer's own PC |
| Commercial licensing infrastructure | [commercial-licensing.md](commercial-licensing.md) | No | First paid license |
| Commercial update hosting (and domain) | [update-hosting.md](update-hosting.md) | No | First installation outside the developer's own PC |
| Pilot barangays | [pilot-deployment.md](pilot-deployment.md) | No | Version 1.0 release |
| Dedicated test lab | [hardware-test-lab.md](hardware-test-lab.md) | No | Release candidate testing |
| Team hiring (QA, business analyst, second developer) | [team-hiring.md](team-hiring.md) | No | When budget allows, or before the pilot |

What is **not** deferred: everything that keeps the MVP correct and safe costs nothing and is still done from the start. That includes the encrypted database, migrations, the audit log, password hashing, tests, the feature registry, license *verification* with development keys, and signed update *verification* with development keys. See [../dev/solo-development-policy.md](../dev/solo-development-policy.md).
