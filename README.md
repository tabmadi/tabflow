# tabflow

tabflow runs the work of AI coding agents and of a person in two places. The work of an agent is a GitHub issue on one GitHub Project board. The work of the person is a task in one Todoist project, which links back to its issue. An agent starts each session with `tabflow next`, records each session in a checkpoint comment, and hands an action to the person with `tabflow ask`.

## What it does

| Command | Does |
| --- | --- |
| `tabflow next` | Shows the issue in progress, each waiting issue whose Todoist tasks are all done, and the top issue of Ready |
| `tabflow list [status]` | Prints the board in order, or the items of one status |
| `tabflow show <ref>` | Prints an issue, its comments, and the open Todoist tasks that link it |
| `tabflow propose <repo> <title> <brief> [label ...]` | Files an issue from a brief, and puts it in Inbox |
| `tabflow ready <ref>` | Moves an issue to Ready, when the person approves it |
| `tabflow start <ref>` | Moves an issue to In progress |
| `tabflow checkpoint <ref> <file>` | Adds a checkpoint comment from a file |
| `tabflow ask <ref> <text> [when]` | Files a Todoist task that links the issue, due on `when` or today, and moves the issue to Waiting |
| `tabflow attach <task> <file> [text]` | Attaches a file of 5 MB or less to a Todoist task |
| `tabflow edit <task> <text> [when]` | Changes a Todoist task of the project. It refuses any other task |
| `tabflow done <ref> [hash ...]` | Closes an issue with a comment of its commits, and moves it to Done |
| `tabflow completed <YYYY-MM-DD>` | Prints the issues closed and the Todoist tasks completed since a date |
| `tabflow setup` | Creates the Todoist project and the labels of the config. A second run changes nothing |

A ref is `#3` in the current repo, `repo#3` under the board owner, or `owner/repo#3`.

The rules of the workflow are in the ADRs: the task model, Confirm and Handoff modes for outward actions, and the human inbox.

## Getting started

You need the GitHub CLI, `gh`, signed in with the `project` scope, and a Todoist API token.

1. Install tabflow, either with Nix or with cargo:

   ```bash
   nix profile install github:tabmadi/tabflow
   ```

   ```bash
   cargo install --locked --git https://github.com/tabmadi/tabflow --tag v0.1.0
   ```

2. Make a GitHub Project with a single-select field `Status` and the options `Inbox`, `Ready`, `In progress`, `Waiting`, and `Done`.
3. Write the config of the next section.
4. Export your Todoist token as `TODOIST_TOKEN`, and run `tabflow setup`.
5. Run `tabflow next` at the start of each session.

## Configuration

tabflow reads `~/.config/tabflow/config.toml`, or the file that `TABFLOW_CONFIG` names. An unknown key is an error.

```toml
[board]
owner = "your-user-or-org"
number = 1
# field = "Status"
# limit = 5000
# statuses = { inbox = "Inbox", ready = "Ready", progress = "In progress", waiting = "Waiting", done = "Done" }

[todoist]
project = "Agenda"
# token-env = "TODOIST_TOKEN"
# token-file = "~/.config/tabflow/todoist-token"
# lang = "en"

# The label of each repo, and its color, for tabflow setup.
[labels]
my-app = "blue"
```

The label of an issue is the name of its repo. A repo with another label holds `.config/tabflow.toml`:

```toml
label = "career"
```

## Decisions

The ADRs in [docs/adr](docs/adr/README.md) record every decision and the reason for it. [ADR-1000](docs/adr/1000-task-model.md) is the task model, [ADR-1100](docs/adr/1100-outward-actions.md) the outward actions, and [ADR-1200](docs/adr/1200-human-inbox.md) the human inbox.

## License

Apache License 2.0, in [LICENSE](LICENSE).
