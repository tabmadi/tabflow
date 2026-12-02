# Agent guide

This guide is for any coding agent that works in this repo. `AGENTS.md` is the one standard, and the repo has no per-tool files such as `CLAUDE.md`.

**Humans are the first developers. The ADRs, `docs/`, and `README.md` rank above this file.** This file holds only operational hints.

## Read first

- [ADR-0000](docs/adr/0000-foundations.md): what this repo is and the ADR process.
- [ADR-0110](docs/adr/0110-rust.md): the crate, clippy, and the test fakes.
- [ADR-1000](docs/adr/1000-task-model.md) to [ADR-1300](docs/adr/1300-configuration.md): the task model, outward actions, the inbox, and the config.
- [docs/adr/README.md](docs/adr/README.md): the ADR index. To check a convention, grep the `Rules` sections first.

## Write in Simple English

Every text follows the Simple English profile in [ADR-0001](docs/adr/0001-documentation-conventions.md#simple-english): docs, ADRs, comments, commit titles, and task descriptions.

- Use common words. One idea per sentence, at most 25 words.
- In prose, use only period, comma, colon, and the possessive apostrophe. No em dash, semicolon, parentheses, or `?`.
- No emoji, no contractions, and no `e.g.` or `etc.`
- No chronology, intensifiers, hedges, or planned work. State what is true now.
- `just lint-prose` checks these rules with tabkit.

## Working in the repo

- Work inside the dev shell: run `nix develop`, or allow direnv. Then run every task as `just <recipe>`.
- Keep the recipe names, per [ADR-0000](docs/adr/0000-foundations.md).
- Add a tool to the dev shell in `flake.nix`, never to a second version manager.
- A new behaviour of a command gets a test in `tests/cli.rs`, against the fake `gh` and the Todoist stub. No test reaches a real service.
- Before you finish a change, run `just check`. `just ci` runs the full sandboxed gate that CI runs.
- Commit messages are a Conventional Commits title only, with no body. Never push unless asked to.
