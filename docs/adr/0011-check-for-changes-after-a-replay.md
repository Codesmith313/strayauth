# 11. Look at every entry again after a replay

Status: accepted, 2026-12-29

## Context

[Decision 7](0007-read-the-ledger-on-demand.md) fetches entries one by one while the call runs. The network can
change one of them in between. The local copy then mixes two ledgers, and a result from it can be wrong in both
directions. Until now only the [limitations](../limitations.md) said so.

## Decision

Decision 7 stays, with this addition. When the probe has ended, ask for all entries that it used once more. Discard
the result and start again with an empty copy if

- an entry is not the same as before, which includes one that appeared or disappeared;
- an entry was modified after the ledger whose number and time the run used.

Do this too when the probe ended in an error, because a mixed copy can be the reason for it. After three runs in
total, give up with an error.

## Consequences

- A result that is printed describes one ledger state.
- A new ledger alone does not repeat a run. Only a change to an entry that was used does.
- Each run costs one more request, or one for every 200 entries. With more than one, the state is still that of one
  moment: whatever was read before the first of them and is unchanged in a later one was also the same in between.
- A contract that changes in almost every ledger may not be checked at all. The error says that trying again may
  help.
- If the second look fails, there is no result, as for every other lookup.

## Rejected

- **Compare ledger numbers.** A ledger closes every few seconds, so almost every run would be repeated.
- **Print the result with a warning.** A program that reads only the exit code would take it as checked.
- **Repeat until nothing changes.** On a busy contract that may never end.
