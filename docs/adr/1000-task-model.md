# ADR-1000: Task model

- **Status:** Accepted
- **Related:** [ADR-1100](1100-outward-actions.md), [ADR-1200](1200-human-inbox.md)
- **Decides:** The task of an agent is one GitHub issue on one board, its status is the only state, and a checkpoint comment records each session.

## Context

An AI agent works in sessions. A session ends, and the next session starts with no memory of the last one. The work needs a record that the next session reads first, and that a person reads on a phone.

The work also spans many repos. A person wants one queue across all of them, and one place to approve what comes next.

## Decision drivers

1. **One queue.** The work of every repo is in one ordered list.
2. **Resumable.** A new session finds the state of a task without a person.
3. **Where the code is.** A task links its commits and pull requests with no extra tool.
4. **A person approves.** No agent starts work that a person did not approve.

## Considered options

| Option | 1 One queue | 2 Resumable | 3 Where the code is | Verdict |
| --- | --- | --- | --- | --- |
| A Markdown file of tasks in each repo | No | Yes | Yes | Rejected on driver 1 |
| A separate tracker, such as Linear or Jira | Yes | Yes | No. A second login and a second link | Rejected on driver 3 |
| **GitHub issues on one GitHub Project board** | **Yes. One board holds the issues of many repos** | **Yes. The comments hold each checkpoint** | **Yes** | **Chosen** |

tabflow reads the board through the GitHub CLI, `gh`, and reuses its login.

| Option | Login | Verdict |
| --- | --- | --- |
| The GitHub GraphQL API directly | A token that tabflow must store | Rejected. A second secret for the same account |
| A GitHub library in Rust | A token that tabflow must store | Rejected for the same reason |
| **The `gh` CLI** | **The login of the person** | **Chosen** |

Sources:

- A GitHub Project holds issues from many repos: [GitHub docs, about Projects](https://docs.github.com/en/issues/planning-and-tracking-with-projects/learning-about-projects/about-projects).

## Decision

**A task is one issue,** in the repo that owns the work. Its body states the goal, the acceptance criteria, the links, and the mode of each outward action, per [ADR-1100](1100-outward-actions.md). A change of scope edits the body.

**One board holds every task.** Its status field has five values:

| Status | Means |
| --- | --- |
| Inbox | Proposed, and not approved |
| Ready | Approved. The order of the column is the rank |
| In progress | An agent works on it |
| Waiting | It waits for a person, through a task of the inbox of [ADR-1200](1200-human-inbox.md) |
| Done | Closed |

**A person approves by moving an issue from Inbox to Ready.** `tabflow next` takes the issue in progress first, then a waiting issue whose inbox tasks are all done, then the top of Ready.

**A checkpoint is a comment** headed `Checkpoint` and the date. It states what is true, the next step, and what blocks it. A checkpoint is never edited, and the latest one is the state of the task.

**A finished task closes with its commits.** `tabflow done` closes the issue with a comment that lists the commit hashes, and moves it to Done.

**A read of the board never drops an item unseen.** A board that reaches the read limit is an error that names the setting.

## Consequences

### Positive

- A session starts with `tabflow next` and has the whole state of its task.
- A person reads and approves the queue in the GitHub app.

### Negative and Risks

- **A private repo keeps the record of its tasks private, and a public repo does not.** An issue in a public repo is an outward action.

## Rules

- A task of an agent is one issue on the board, in the repo that owns the work.
- The status field of the board is the only state of a task, with the values Inbox, Ready, In progress, Waiting, and Done.
- The order of Ready is the rank. The board has no priority field.
- A person approves a task by moving it from Inbox to Ready.
- A checkpoint is a comment headed `Checkpoint` and the date, and it is never edited.
- `tabflow done` closes an issue with a comment of its commits.
- A read of the board that reaches its limit is an error, never a silent cut.
- tabflow reaches GitHub only through `gh` and the login of the person.
