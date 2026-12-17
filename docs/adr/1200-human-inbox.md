# ADR-1200: Human inbox

- **Status:** Accepted
- **Related:** [ADR-1000](1000-task-model.md), [ADR-1100](1100-outward-actions.md)
- **Decides:** An action of a person is a Todoist task in one project that links its issue, and an agent writes to it only through tabflow.

## Context

An agent often waits for a person: a reply to send, a file to sign, a decision. The person already keeps a to-do list on a phone, with reminders. A board on GitHub is the queue of the agents, not of the person.

## Decision drivers

1. **On the phone of the person.** A task reaches the person with a reminder.
2. **Linked to the work.** Each task leads back to its issue.
3. **Bounded.** An agent writes only to its own project, never to the other lists of the person.

## Considered options

| Option | 1 On the phone | 2 Linked | 3 Bounded | Verdict |
| --- | --- | --- | --- | --- |
| GitHub issues as the inbox | No reminders | Yes | Yes | Rejected on driver 1 |
| A calendar | Yes | A link in the event | No. The calendar is the whole day of the person | Rejected on driver 3 |
| Email to self | Yes | Yes | No. Nothing marks a task done | Rejected |
| **One Todoist project** | **Yes, with due dates and reminders** | **Yes. The description holds the issue URL** | **Yes. tabflow refuses a task outside the project** | **Chosen** |

Sources:

- The Todoist API v1: [Todoist developer docs](https://developer.todoist.com/api/v1/).

## Decision

**An action of a person is one task in one Todoist project.** The description holds the exact URL of its issue, and a label names its repo.

**A task links an issue only by the exact URL.** The URL of issue 1 does not match the URL of issue 12.

**Every task has a due date,** in the words of Todoist, such as `monday 9am`. A task without a date drops out of the person's Today view and is forgotten. So `ask` with no `when` files a task due today. No label marks a wait.

**An agent writes to the inbox only through tabflow:** `ask` files a task and moves the issue to Waiting, `attach` adds a file to a task, and `edit` changes a task. `edit` refuses a task outside the project, because that task is the person's own.

**An attachment is 5 MB or less.** tabflow checks the size before it sends anything.

**A request that never reached the server is sent again,** up to five tries. A request that reached the server is never sent again, so no task is filed twice.

## Consequences

### Positive

- A person sees every wait of every agent in one list, with its reminder.
- `tabflow next` knows that a waiting issue can resume when its tasks are done.

### Negative and Risks

- **Todoist is a service of one company.** The inbox sits behind one module of tabflow, so another inbox replaces one file.

## Rules

- An action of a person is one task in the configured Todoist project.
- A task links its issue by the exact URL in its description, and a label names its repo.
- Every task of `ask` has a due date, and it is today when the agent gives no `when`. A wait has a due date, never a label.
- An agent writes to the inbox only through `tabflow ask`, `tabflow attach`, and `tabflow edit`.
- `tabflow edit` refuses a task outside the project.
- An attachment is 5 MB or less, and tabflow checks it before it sends anything.
- Only a request that never reached the server is sent again.
