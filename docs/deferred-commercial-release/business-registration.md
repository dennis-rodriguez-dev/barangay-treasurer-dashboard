# Business registration

**Status: Deferred Until Commercial Release**

## What it is

Registering the seller as a legal business in the Philippines: a sole proprietorship with DTI, or a corporation or one-person corporation with SEC, followed by Mayor's/Business Permit and BIR registration (TIN, authority to print or use invoices or receipts).

## Why the procedure exists

- Barangays and LGUs pay suppliers only through government procurement. That needs a registered supplier with BIR invoices and, for most purchases, PhilGEPS registration.
- Code-signing certificate authorities verify the legal identity of the publisher. The registered name becomes the "Publisher" shown by Windows.
- Contracts, warranties and the EULA need a legal party to bind.
- Income from software sales must be declared to BIR.

## Industry-standard procedure (when triggered)

1. Choose the form: a DTI sole proprietorship (simplest for one person) or an SEC one-person corporation (limits personal liability).
2. Register the business name (DTI) or incorporate (SEC).
3. Get a Barangay Clearance and a Mayor's/Business Permit where the business is based.
4. Register with BIR: TIN for the business, books of accounts, invoices or receipts.
5. Register on PhilGEPS as a supplier, as required by LGU procurement.
6. Open a business bank account.
7. Record the final registered name in `docs/dev/project-identity.md`. It must match the code-signing certificate and installer publisher exactly.

## Interim approach during MVP development

- Develop in the personal GitHub repository `dennis-rodriguez-dev/barangay-treasurer-dashboard`.
- Use a working product name and a neutral, permanent app identifier that does not need a company name (see `docs/dev/project-identity.md`).
- Do not sell, invoice or sign agreements with any barangay.

## Trigger to un-defer

The first barangay (or municipality) agrees to buy, or a pilot needs a signed agreement.
