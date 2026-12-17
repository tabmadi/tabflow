//! tabflow: the work of AI agents and a person, on a GitHub board and in a Todoist inbox.

mod commands;
mod config;
mod github;
mod refs;
mod todoist;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Parser, Subcommand};

use crate::commands::App;

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

/// A ref is `#3` in the current repo, `repo#3` under the board owner, or `owner/repo#3`.
#[derive(Subcommand)]
enum Cmd {
    /// Create the Todoist project and the labels of the config. A second run changes nothing
    Setup,
    /// Show the issue in progress, each waiting issue that is ready to resume, and the top issue of Ready
    Next,
    /// Print the board in order, or the items of one status
    List { status: Option<String> },
    /// Print an issue, its comments, and the open Todoist tasks that link it
    Show { issue: String },
    /// File an issue from a brief, and put it in the inbox status of the board
    Propose {
        /// `repo` under the board owner, or `owner/repo`
        repo: String,
        title: String,
        brief: PathBuf,
        labels: Vec<String>,
    },
    /// Move an issue to the in-progress status
    Start { issue: String },
    /// Move an issue to the ready status, when the person approves it
    Ready { issue: String },
    /// Add a checkpoint comment to an issue, from a file
    Checkpoint { issue: String, file: PathBuf },
    /// Add a Todoist task that links the issue, and move the issue to the waiting status
    Ask {
        issue: String,
        text: String,
        /// A due date in the words of Todoist, such as `tomorrow 9am`. Without it, the task is due today
        when: Option<String>,
    },
    /// Attach a file of 5 MB or less to a Todoist task, in a comment
    Attach {
        task: String,
        file: PathBuf,
        text: Option<String>,
    },
    /// Change the text and the due date of a Todoist task of the project
    Edit {
        task: String,
        text: String,
        when: Option<String>,
    },
    /// Close an issue with a comment of its commits, and move it to the done status
    Done { issue: String, hashes: Vec<String> },
    /// Print the issues closed and the Todoist tasks completed since a date
    Completed { since: String },
}

fn run(cli: Cli) -> Result<()> {
    let app = App {
        cfg: config::load()?,
    };
    let s = app.cfg.board.statuses.clone();
    match cli.command {
        Cmd::Setup => app.setup(),
        Cmd::Next => app.next(),
        Cmd::List { status } => app.list(status.as_deref()),
        Cmd::Show { issue } => app.show(&app.issue(&issue)?),
        Cmd::Propose {
            repo,
            title,
            brief,
            labels,
        } => app.propose(&repo, &title, &brief, &labels),
        Cmd::Start { issue } => app.set(&app.issue(&issue)?, &s.progress),
        Cmd::Ready { issue } => app.set(&app.issue(&issue)?, &s.ready),
        Cmd::Checkpoint { issue, file } => app.checkpoint(&app.issue(&issue)?, &file),
        Cmd::Ask { issue, text, when } => app.ask(&app.issue(&issue)?, &text, when.as_deref()),
        Cmd::Attach { task, file, text } => app.attach(&task, &file, text.as_deref()),
        Cmd::Edit { task, text, when } => app.edit(&task, &text, when.as_deref()),
        Cmd::Done { issue, hashes } => app.done(&app.issue(&issue)?, &hashes),
        Cmd::Completed { since } => app.completed(&since),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tabflow: {e:#}");
            ExitCode::FAILURE
        }
    }
}
