# Team hiring: QA, business analyst and second developer

**Status: Deferred Until Commercial Release**

## What it is

The roadmap assumed two developers, a part-time QA and a business analyst who knows barangay treasury.

## Why the procedure exists

- A second reviewer catches mistakes the author cannot see.
- A business analyst checks that the software matches real treasury practice.
- Separate QA prevents "testing what I built, the way I built it".

## Industry-standard procedure (when triggered)

1. Bring in a part-time reviewer or tester for each milestone's acceptance testing.
2. Engage a retired or current barangay treasurer or bookkeeper as a paid adviser to review business rules and reports.
3. Turn on required pull-request reviews and CODEOWNERS.

## Interim approach during MVP development (solo)

- Every change goes through a pull request, even when you are the only reviewer, using the self-review checklist in `docs/dev/solo-development-policy.md`.
- Automated tests replace most manual QA: the golden-month fixture, migration tests and permission tests run on every push.
- Write each milestone's acceptance criteria as tests before marking the milestone done.
- Note business-rule questions in `docs/dev/open-questions.md` for a future adviser or pilot accountant.

## Trigger to un-defer

When budget allows a part-time reviewer, or before the pilot.
