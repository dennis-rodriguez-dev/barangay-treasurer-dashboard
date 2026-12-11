# Legal review and EULA (including Data Privacy Act compliance)

**Status: Deferred Until Commercial Release**

## What it is

- An **End User License Agreement (EULA)** shown by the installer, defining what the barangay may do with the software, warranty limits and support terms.
- **Data Privacy Act of 2012 (RA 10173)** compliance: the app stores personal information (payor names on ORs, supplier details, user names) of a government office.

## Why the procedure exists

- Without a EULA, copying, resale and liability limits are unclear.
- Under RA 10173 the barangay is the personal information controller and the vendor may act as a processor when supporting the system (for example, receiving backups for troubleshooting). This needs clear terms, security measures and breach procedures.
- Government buyers may ask for these documents during procurement.

## Industry-standard procedure (when triggered)

1. Have a lawyer draft or review the EULA and a support or maintenance agreement.
2. Prepare a privacy notice and a short data-processing agreement for any support that involves customer data.
3. Document the security measures already built in (encryption at rest, encrypted backups, access control, audit log). These map to the "reasonable and appropriate security measures" the law requires.
4. Define a breach-handling procedure (who to notify, within what time).
5. Check the National Privacy Commission's current registration requirements for the vendor and for customers.
6. Put the final EULA text into the installer.

## Interim approach during MVP development

- Use only synthetic test data. Never load real barangay records on the development PC.
- Keep data minimisation in the design: no data fields beyond what treasury forms need.
- A placeholder EULA ("Pre-release software, for evaluation only, no warranty") may be shown by development installers.

## Trigger to un-defer

Before any real barangay data is entered into the system, or before the first sale, whichever comes first.
