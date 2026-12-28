# 10. A panic is not a broken invariant

Status: accepted, 2026-12-28

## Context

Invariants and watched numbers are the author's code, and that code can panic, for example on `unwrap`. A
panic used to end the whole probe. The author got no report and had to find out which closure it was.

## Decision

- When the code of an invariant or a watched number panics after a replay, the entry gets the verdict
  `Skipped`, with the name. The other entries are replayed in environments of their own and keep their results.
- When it panics before or after the ordinary call, there is nothing to compare with. The probe ends in an
  error with the name.

A panic gives no answer. The rule may hold, or it may not. Following
[decision 5](0005-not-checked-is-not-safe.md), a missing answer is shown as missing, and every assertion fails
on it.

## Consequences

- If one invariant is false and another one panics after the same replay, the report names only the one that
  panicked. The next run names the broken one, once the panic is repaired.
- A replay can cause the panic, for example by leaving a state that the author did not expect. The author
  learns the name and has to look.

## Rejected

- **Counting a panic as broken.** The report would claim harm that nobody has shown, and a typing mistake in
  a test would look like a hole in the contract.
- **Leaving the closure out and judging by the others.** The entry could then look harmless although one
  question about it has no answer.
