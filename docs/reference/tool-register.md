# Tool register

This register lists every tool that the repo runs, builds with, or generates from, per [ADR-0002](../adr/0002-tool-adoption.md). A row states facts and points to the ADR that chose the tool. The reasons and the rejected options live in that ADR.

The tier is the exit cost: **1** is months, and it can touch user data. **2** is weeks, behind a stable interface. **3** is days, inside one package or one build step. Licence and governance are recorded and do not veto a tool.

## Tier 1: structural

| Tool | Concern | Owning ADR | Licence | Governance | Runner-up | Recorded against |
| --- | --- | --- | --- | --- | --- | --- |
| Rust | the language | [0110](../adr/0110-rust.md) | MIT or Apache-2.0 | Rust Foundation | the Go language | Bash with jq, Python, the Go language |
| Nix | the environment, the checks, and the packages | [0100](../adr/0100-toolchain.md) | LGPL-2.1 | NixOS Foundation | none | mise, asdf, Dev Containers, devbox, Flox, devenv, pixi, Guix |

## Tier 2: substitutable

| Tool | Concern | Owning ADR | Licence | Governance | Recorded against |
| --- | --- | --- | --- | --- | --- |
| tabkit | the shared dev shell, hooks, checks, and custom rules | [0104](../adr/0104-formatters-and-linters.md) | Apache-2.0 | one maintainer | Review only, a script for each rule, Semgrep, ast-grep |
| `just` | the task runner | [0103](../adr/0103-tasks.md) | CC0-1.0 | one maintainer | Make, Task, npm scripts, Flake apps, mise tasks, Earthly |
| GitHub Actions | the quality gate | [0101](../adr/0101-source-control-and-ci.md) | proprietary service | GitHub | the pre-push hook only, a CI system outside the forge |
| GitHub CLI | the board and the issues | [1000](../adr/1000-task-model.md) | MIT | GitHub | the GitHub GraphQL API directly, a GitHub library in Rust |
| Todoist | the human inbox | [1200](../adr/1200-human-inbox.md) | proprietary service | Doist | GitHub issues as the inbox, a calendar, email to self |
| Renovate | dependency updates | [0102](../adr/0102-dependency-updates.md) | AGPL-3.0 | Mend | by hand, Dependabot |

## Tier 3: library

| Tool | Used for | Picked over |
| --- | --- | --- |
| flake-parts | the module system of the flake | a plain flake, flake-utils |
| git-hooks.nix with prek | the git hooks | husky, pre-commit, lefthook |
| cocogitto | the commit message check | commitlint, committed |
| gitleaks | the secret scan | trufflehog, detect-secrets |
| dprint | JSON, JSONC, TOML, and YAML formatting | Biome, Taplo, yamlfmt, Prettier |
| rumdl | Markdown linting and formatting | markdownlint-cli2, mdformat |
| nixfmt | Nix formatting | none, it is the official formatter of Nix |
| actionlint | the workflow lint | zizmor |
| Zed | the supported editor | VS Code, a JetBrains IDE, Neovim, Helix |
| clap | the command-line parser | argh, a parser by hand |
| serde and serde_json | JSON and TOML data | parsing by hand |
| ureq | HTTPS calls to Todoist | reqwest, curl as a subprocess |
| toml | the config file | a JSON config |
