//! The board and the issues, through the `gh` CLI and its login, per ADR-1000.

use std::io::Write;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::Value;

use crate::config::Board;
use crate::refs::Issue;

/// Runs `gh` and returns its standard output. A failure prints what `gh` said.
fn gh(args: &[&str], stdin: Option<&str>) -> Result<String> {
    let mut cmd = Command::new("gh");
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    if stdin.is_some() {
        cmd.stdin(Stdio::piped());
    }
    let mut child = cmd
        .spawn()
        .context("cannot run gh. Install the GitHub CLI and sign in")?;
    if let Some(text) = stdin {
        child
            .stdin
            .take()
            .context("gh has no standard input")?
            .write_all(text.as_bytes())?;
    }
    let out = child.wait_with_output()?;
    if !out.status.success() {
        bail!(
            "gh {} failed: {}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn json<T: for<'de> Deserialize<'de>>(args: &[&str]) -> Result<T> {
    let text = gh(args, None)?;
    serde_json::from_str(&text).with_context(|| format!("gh {} gave no valid JSON", args.join(" ")))
}

#[derive(Debug, Deserialize)]
pub struct Item {
    pub id: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub content: Content,
}

#[derive(Debug, Default, Deserialize)]
pub struct Content {
    #[serde(default)]
    pub url: Option<String>,
}

impl Item {
    /// The issue of the item. A draft or a pull request has none.
    pub fn issue(&self) -> Option<Issue> {
        self.content.url.as_deref().and_then(Issue::from_url)
    }
}

#[derive(Deserialize)]
struct Items {
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Fields {
    fields: Vec<Field>,
}

#[derive(Deserialize)]
struct Field {
    id: String,
    name: String,
    #[serde(default)]
    options: Vec<Opt>,
}

#[derive(Deserialize)]
struct Opt {
    id: String,
    name: String,
}

pub struct Github<'a> {
    board: &'a Board,
    number: String,
}

impl<'a> Github<'a> {
    pub fn new(board: &'a Board) -> Self {
        Self {
            board,
            number: board.number.to_string(),
        }
    }

    /// Every item of the board, in board order. A board at the read limit is an error, so no item is lost unseen.
    pub fn items(&self) -> Result<Vec<Item>> {
        let limit = self.board.limit.to_string();
        let list: Items = json(&[
            "project",
            "item-list",
            &self.number,
            "--owner",
            &self.board.owner,
            "--format",
            "json",
            "--limit",
            &limit,
        ])?;
        if list.items.len() >= self.board.limit as usize {
            bail!(
                "the board has {} items or more. Raise board.limit in the config",
                self.board.limit
            );
        }
        Ok(list.items)
    }

    /// The item of an issue, added to the board when it is missing.
    fn item_id(&self, issue: &Issue) -> Result<String> {
        let url = issue.url();
        if let Some(item) = self
            .items()?
            .into_iter()
            .find(|i| i.content.url.as_deref() == Some(url.as_str()))
        {
            return Ok(item.id);
        }
        let added: Value = json(&[
            "project",
            "item-add",
            &self.number,
            "--owner",
            &self.board.owner,
            "--url",
            &url,
            "--format",
            "json",
        ])?;
        added["id"]
            .as_str()
            .map(str::to_owned)
            .context("gh project item-add gave no item id")
    }

    pub fn set_status(&self, issue: &Issue, status: &str) -> Result<()> {
        let item = self.item_id(issue)?;
        let project: Value = json(&[
            "project",
            "view",
            &self.number,
            "--owner",
            &self.board.owner,
            "--format",
            "json",
        ])?;
        let project_id = project["id"]
            .as_str()
            .context("gh project view gave no project id")?;
        let fields: Fields = json(&[
            "project",
            "field-list",
            &self.number,
            "--owner",
            &self.board.owner,
            "--format",
            "json",
            "--limit",
            "100",
        ])?;
        let field = fields
            .fields
            .iter()
            .find(|f| f.name == self.board.field)
            .with_context(|| format!("the board has no field named {}", self.board.field))?;
        let option = field
            .options
            .iter()
            .find(|o| o.name == status)
            .with_context(|| format!("the board has no {} called {status}", self.board.field))?;
        gh(
            &[
                "project",
                "item-edit",
                "--project-id",
                project_id,
                "--id",
                &item,
                "--field-id",
                &field.id,
                "--single-select-option-id",
                &option.id,
            ],
            None,
        )?;
        Ok(())
    }

    /// The issues of the board owner closed on or after a date, as `gh search issues` gives them.
    pub fn closed_since(&self, since: &str) -> Result<Vec<Value>> {
        let closed = format!(">={since}");
        json(&[
            "search",
            "issues",
            "--owner",
            &self.board.owner,
            "--state",
            "closed",
            "--closed",
            &closed,
            "--json",
            "repository,number,title,closedAt",
            "--limit",
            "1000",
        ])
    }
}

pub fn view(issue: &Issue) -> Result<Value> {
    json(&[
        "issue",
        "view",
        &issue.number.to_string(),
        "-R",
        &issue.slug(),
        "--json",
        "title,state,labels,body,comments",
    ])
}

/// Files an issue and returns it.
pub fn create(
    owner: &str,
    repo: &str,
    title: &str,
    body: &str,
    labels: &[String],
) -> Result<Issue> {
    let slug = format!("{owner}/{repo}");
    let mut args = vec![
        "issue",
        "create",
        "-R",
        &slug,
        "--title",
        title,
        "--body-file",
        "-",
    ];
    for label in labels {
        args.push("--label");
        args.push(label);
    }
    let url = gh(&args, Some(body))?;
    let url = url.trim();
    Issue::from_url(url).with_context(|| format!("gh issue create gave no issue URL: {url}"))
}

pub fn comment(issue: &Issue, body: &str) -> Result<()> {
    gh(
        &[
            "issue",
            "comment",
            &issue.number.to_string(),
            "-R",
            &issue.slug(),
            "--body-file",
            "-",
        ],
        Some(body),
    )?;
    Ok(())
}

pub fn close(issue: &Issue, comment: &str) -> Result<()> {
    gh(
        &[
            "issue",
            "close",
            &issue.number.to_string(),
            "-R",
            &issue.slug(),
            "--comment",
            comment,
        ],
        None,
    )?;
    Ok(())
}
