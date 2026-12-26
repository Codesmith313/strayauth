# Contributing

Thank you for looking. This page says how to get a change in.

## Pick something

- Issues that are open and unassigned are free. Comment to claim one, and wait until you are assigned
  before you start, so that two people do not do the same work.
- If you hear nothing within 5 business days, ask again in the issue.
- For something new, start in Discussions. Report a bug or ask a question in [Q&A](https://github.com/standing-order-labs/strayauth/discussions/categories/q-a),
  and suggest an idea in [Ideas](https://github.com/standing-order-labs/strayauth/discussions/categories/ideas).
  Only collaborators can create issues. The maintainer turns accepted reports and ideas into issues and
  credits the person who brought them. A small repair needs no issue.
- An issue that stays quiet for 10 days after it was assigned may go to someone else. Tell us if you
  need longer. That is fine.

## Make the change

1. Fork the repository and create a branch.
2. Set up as [Development](docs/development.md) describes.
3. Write the test first when you repair something. It should fail before your change.
4. Update the page in `docs/` that describes what you changed, and add a line to
   [CHANGELOG.md](CHANGELOG.md) if users will notice.
5. Run the checks listed in [Development](docs/development.md#checks).
6. Open a pull request. If it finishes an issue, its description must include
   `Closes #<issue number>`.

Keep one pull request to one topic. Commit messages start with a type, such as `fix(lib): ...` or
`docs: ...`, and say why in the body when the reason is not obvious.

## What gets accepted

A change is merged when CI is green, a maintainer has understood it, and these hold:

- A result that is not known to be clean is never printed as clean.
- The command line still cannot sign with a real key or submit anything.
- New behaviour has a test that fails without it. Tests are not removed or loosened to get to green.
- `unwrap` and `panic!` stay out of code that handles outside input. Tests and assertions may use them.
- Text is in plain words and claims nothing that was not run.

You may use AI tools. You are the author of what you submit: run it, and be ready to explain every
line in review.

## Security

Do not post in public, in an issue or in Discussions, about a wrong clean result that could hide a fault
in a live contract, or about a fault in somebody's deployed contract. See [SECURITY.md](SECURITY.md).

By contributing you agree that your work is licensed under [Apache-2.0](LICENSE) and that you follow
the [code of conduct](CODE_OF_CONDUCT.md).
