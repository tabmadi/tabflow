# ADR-1300: Configuration

- **Status:** Accepted
- **Related:** [ADR-0202](0202-secrets.md), [ADR-1000](1000-task-model.md), [ADR-1200](1200-human-inbox.md)
- **Decides:** One config file of the person names the board and the inbox, and the Todoist token never lives in a repo.

## Context

The board, the inbox project, and the status names differ for each person. The tool runs in many repos, and the setting of each repo is small. The Todoist token opens every task of the person, so it is a secret.

## Decision drivers

1. **One place for the person.** A change of the board is one edit.
2. **No secret in a repo,** per [ADR-0202](0202-secrets.md).
3. **A wrong key fails.** A typo in the config is an error, not a silent default.

## Considered options

| Option | 1 One place | 2 No secret in a repo | 3 A wrong key fails | Verdict |
| --- | --- | --- | --- | --- |
| A config file in every repo | No | Only with care | Yes | Rejected on driver 1 |
| Environment variables only | No. Each shell and each repo sets them | Yes | No | Rejected on drivers 1 and 3 |
| **One TOML file of the person, an optional file in a repo, and the token from the environment or a file** | **Yes** | **Yes** | **Yes. Unknown keys are refused** | **Chosen** |

## Decision

**The config file is `~/.config/tabflow/config.toml`,** or `$XDG_CONFIG_HOME/tabflow/config.toml`. `TABFLOW_CONFIG` names another file. The file names the board, its status field and values, and its read limit. It also names the Todoist project, and the labels that `setup` creates.

**A repo can hold `.config/tabflow.toml`** with its label, when the label is not the name of the repo.

**The Todoist token comes from the environment variable** named in the config, by default `TODOIST_TOKEN`, or from a token file outside the repo.

**An unknown key is an error.**

## Consequences

### Positive

- A person moves to another board with one edit.
- The token stays out of every repo and every task.

### Negative and Risks

- **A token in an environment variable is visible to the processes of the shell.** Accepted for a personal tool. A token file with mode 600 is the alternative.

## Rules

- The config of the person names the board and the inbox. A repo file sets only the label of the repo.
- The Todoist token comes from the environment or a token file, never from a repo.
- An unknown key in a config file is an error.
