//! The commands of tabflow. Each one reads or writes the board, an issue, or the inbox.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::config::{self, Config};
use crate::github::{self, Github, Item};
use crate::refs::{self, Issue};
use crate::todoist::{self, Todoist};

/// The due date of a task that `ask` files with no `when`, in the words of Todoist.
const DEFAULT_DUE: &str = "today";

pub struct App {
    pub cfg: Config,
}

impl App {
    fn github(&self) -> Github<'_> {
        Github::new(&self.cfg.board)
    }

    fn todoist(&self) -> Result<Todoist> {
        Ok(Todoist::new(
            &self.cfg.todoist.api,
            self.cfg.todoist.token()?,
        ))
    }

    pub fn issue(&self, text: &str) -> Result<Issue> {
        refs::parse(text, &self.cfg.board.owner, refs::current_repo)
    }

    fn short(&self, issue: &Issue) -> String {
        issue.short(&self.cfg.board.owner)
    }

    /// The Todoist label of a repo: the label of its `.config/tabflow.toml` when it is the current repo, else its name.
    fn label(issue: &Issue) -> Result<String> {
        if let Ok((owner, repo)) = refs::current_repo()
            && owner == issue.owner
            && repo == issue.repo
            && let Some(label) = config::load_repo(Path::new("."))?.label
        {
            return Ok(label);
        }
        Ok(issue.repo.clone())
    }

    fn status_name(&self, name: &str) -> Result<String> {
        let all = self.cfg.board.statuses.all();
        if all.contains(&name) {
            return Ok(name.to_owned());
        }
        bail!("{name} is not a status: {}", all.join(", "))
    }

    fn line(&self, item: &Item) -> Option<String> {
        let issue = item.issue()?;
        Some(format!(
            "{}  {}  {}",
            self.short(&issue),
            item.status.as_deref().unwrap_or("none"),
            item.title.as_deref().unwrap_or("")
        ))
    }

    pub fn setup(&self) -> Result<()> {
        let t = self.todoist()?;
        let name = &self.cfg.todoist.project;
        if t.project_id(name)?.is_none() {
            t.post("/projects", &json!({ "name": name }))?;
            println!("created the Todoist project {name}");
        }
        let project = t.require_project(name)?;
        let description = self.cfg.todoist.description.clone().unwrap_or_else(|| {
            "Each task is one action of a person. Its description links its GitHub issue.".into()
        });
        t.post(
            &format!("/projects/{project}"),
            &json!({ "description": description }),
        )?;
        let existing = t.all("/labels")?;
        for (label, color) in &self.cfg.labels {
            if !existing.iter().any(|l| l["name"] == label.as_str()) {
                t.post("/labels", &json!({ "name": label, "color": color }))?;
                println!("created the label {label}");
            }
        }
        println!("Todoist has the project {name} and the labels of the config");
        Ok(())
    }

    pub fn list(&self, status: Option<&str>) -> Result<()> {
        let status = status.map(|s| self.status_name(s)).transpose()?;
        for item in self.github().items()? {
            if (status.is_none() || item.status == status)
                && let Some(line) = self.line(&item)
            {
                println!("{line}");
            }
        }
        Ok(())
    }

    pub fn next(&self) -> Result<()> {
        let s = &self.cfg.board.statuses;
        let items = self.github().items()?;
        if let Some(issue) = items
            .iter()
            .find(|i| i.status.as_deref() == Some(s.progress.as_str()))
            .and_then(Item::issue)
        {
            println!("({})", s.progress);
            return self.show(&issue);
        }
        let waiting: Vec<Issue> = items
            .iter()
            .filter(|i| i.status.as_deref() == Some(s.waiting.as_str()))
            .filter_map(Item::issue)
            .collect();
        if !waiting.is_empty() {
            let t = self.todoist()?;
            let project = t.require_project(&self.cfg.todoist.project)?;
            let open = t.tasks(&project)?;
            for issue in waiting {
                let url = issue.url();
                if !open.iter().any(|task| todoist::links(task, &url)) {
                    println!(
                        "({}, and every Todoist task of it is done) {}",
                        s.waiting,
                        self.short(&issue)
                    );
                }
            }
        }
        if let Some(issue) = items
            .iter()
            .find(|i| i.status.as_deref() == Some(s.ready.as_str()))
            .and_then(Item::issue)
        {
            println!("({})", s.ready);
            return self.show(&issue);
        }
        println!("No issue is in {} or {}.", s.progress, s.ready);
        Ok(())
    }

    pub fn show(&self, issue: &Issue) -> Result<()> {
        let v = github::view(issue)?;
        let mut labels = String::new();
        for name in v["labels"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|l| l["name"].as_str())
        {
            labels.push_str(" @");
            labels.push_str(name);
        }
        println!(
            "{} {}  [{}]{labels}\n\n{}",
            self.short(issue),
            v["title"].as_str().unwrap_or(""),
            v["state"].as_str().unwrap_or(""),
            v["body"].as_str().unwrap_or("")
        );
        for c in v["comments"].as_array().into_iter().flatten() {
            let date: String = c["createdAt"]
                .as_str()
                .unwrap_or("")
                .chars()
                .take(10)
                .collect();
            println!(
                "\n--- comment {date} by {}\n{}",
                c["author"]["login"].as_str().unwrap_or("unknown"),
                c["body"].as_str().unwrap_or("")
            );
        }
        let t = self.todoist()?;
        let project = t.require_project(&self.cfg.todoist.project)?;
        let url = issue.url();
        let linked: Vec<Value> = t
            .tasks(&project)?
            .into_iter()
            .filter(|task| todoist::links(task, &url))
            .collect();
        if !linked.is_empty() {
            println!("\n## Open Todoist tasks\n");
            for task in linked {
                let due = todoist::due(&task)
                    .map(|d| format!(", due {d}"))
                    .unwrap_or_default();
                println!(
                    "- {} {}{due}",
                    todoist::id(&task["id"]).unwrap_or_default(),
                    task["content"].as_str().unwrap_or("")
                );
            }
        }
        Ok(())
    }

    pub fn propose(&self, repo: &str, title: &str, brief: &Path, labels: &[String]) -> Result<()> {
        let body = fs::read_to_string(brief)
            .with_context(|| format!("{} is not a readable file", brief.display()))?;
        let (owner, name) = match repo.split_once('/') {
            Some((o, r)) => (o.to_owned(), r.to_owned()),
            None => (self.cfg.board.owner.clone(), repo.to_owned()),
        };
        let issue = github::create(&owner, &name, title, &body, labels)?;
        self.set(&issue, &self.cfg.board.statuses.inbox.clone())
    }

    pub fn set(&self, issue: &Issue, status: &str) -> Result<()> {
        self.github().set_status(issue, status)?;
        println!("{} is in {status}", self.short(issue));
        Ok(())
    }

    pub fn checkpoint(&self, issue: &Issue, file: &Path) -> Result<()> {
        let text = fs::read_to_string(file)
            .with_context(|| format!("{} is not a readable file", file.display()))?;
        let body = format!("## Checkpoint {}\n\n{text}", today());
        github::comment(issue, &body)?;
        println!("{} has a checkpoint", self.short(issue));
        Ok(())
    }

    pub fn ask(&self, issue: &Issue, text: &str, when: Option<&str>) -> Result<()> {
        let t = self.todoist()?;
        let project = t.require_project(&self.cfg.todoist.project)?;
        let mut body = todoist::task_body(text, &issue.url(), &project, &Self::label(issue)?);
        // A task without a date drops out of the person's Today view, so a task with no `when` is due today.
        let when = when.filter(|w| !w.is_empty()).unwrap_or(DEFAULT_DUE);
        self.due(&mut body, Some(when));
        let created = t.post("/tasks", &body)?;
        let due = todoist::due(&created)
            .map(|d| format!(", due {d}"))
            .unwrap_or_default();
        println!(
            "{} is in {}{due}: {}",
            todoist::id(&created["id"]).unwrap_or_default(),
            self.cfg.todoist.project,
            created["content"].as_str().unwrap_or("")
        );
        self.set(issue, &self.cfg.board.statuses.waiting.clone())
    }

    fn due(&self, body: &mut Value, when: Option<&str>) {
        if let Some(when) = when.filter(|w| !w.is_empty()) {
            body["due_string"] = json!(when);
            body["due_lang"] = json!(self.cfg.todoist.lang);
        }
    }

    pub fn attach(&self, task: &str, file: &Path, text: Option<&str>) -> Result<()> {
        let t = self.todoist()?;
        let attachment = t.upload(file)?;
        let name = file
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
            .to_owned();
        t.post(
            "/comments",
            &json!({ "task_id": task, "content": text.unwrap_or(&name), "attachment": attachment }),
        )?;
        println!("{task} has the file {name}");
        Ok(())
    }

    /// Changes a task of the project. A task outside the project is the person's own, so it is refused.
    pub fn edit(&self, task: &str, text: &str, when: Option<&str>) -> Result<()> {
        let t = self.todoist()?;
        let project = t.require_project(&self.cfg.todoist.project)?;
        let current = t.get(&format!("/tasks/{task}"))?;
        if todoist::id(&current["project_id"]).as_deref() != Some(project.as_str()) {
            bail!(
                "{task} is not in {}, so it is a task of the person",
                self.cfg.todoist.project
            );
        }
        let mut body = json!({ "content": text });
        self.due(&mut body, when);
        let updated = t.post(&format!("/tasks/{task}"), &body)?;
        let due = todoist::due(&updated)
            .map(|d| format!(", due {d}"))
            .unwrap_or_default();
        println!(
            "{task} is changed{due}: {}",
            updated["content"].as_str().unwrap_or("")
        );
        Ok(())
    }

    pub fn done(&self, issue: &Issue, hashes: &[String]) -> Result<()> {
        let comment = if hashes.is_empty() {
            "Done.".to_owned()
        } else {
            format!("Done. Commits: {}", hashes.join(" "))
        };
        github::close(issue, &comment)?;
        self.set(issue, &self.cfg.board.statuses.done.clone())
    }

    pub fn completed(&self, since: &str) -> Result<()> {
        if !valid_date(since) {
            bail!("{since} is not a date. Write YYYY-MM-DD");
        }
        println!("## Issues");
        let mut lines: Vec<String> = self
            .github()
            .closed_since(since)?
            .iter()
            .map(|i| {
                let date: String = i["closedAt"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(10)
                    .collect();
                format!(
                    "{date}  {}#{}  {}",
                    i["repository"]["name"].as_str().unwrap_or(""),
                    i["number"],
                    i["title"].as_str().unwrap_or("")
                )
            })
            .collect();
        lines.sort();
        for line in lines {
            println!("{line}");
        }
        println!("\n## Todoist tasks of {}", self.cfg.todoist.project);
        let t = self.todoist()?;
        let project = t.require_project(&self.cfg.todoist.project)?;
        let done = t.get(&format!(
            "/tasks/completed/by_completion_date?since={since}T00:00:00Z&until={}&project_id={project}&limit=200",
            now_utc()
        ))?;
        for task in done["items"].as_array().into_iter().flatten() {
            let date: String = task["completed_at"]
                .as_str()
                .unwrap_or("")
                .chars()
                .take(10)
                .collect();
            println!(
                "{date}  {}  {}",
                task["content"].as_str().unwrap_or(""),
                task["description"].as_str().unwrap_or("")
            );
        }
        Ok(())
    }
}

fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// The days since 1970-01-01 as a civil date, by the algorithm of Howard Hinnant.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
    let m = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(1);
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

fn seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

fn today() -> String {
    let (y, m, d) = civil(seconds().div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

fn now_utc() -> String {
    let secs = seconds();
    let (year, month, day) = civil(secs.div_euclid(86_400));
    let time = secs.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        time / 3600,
        time % 3600 / 60,
        time % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_count_is_a_civil_date() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_424), (2025, 12, 2));
        assert_eq!(civil(11_016), (2000, 2, 29));
    }

    #[test]
    fn a_date_has_the_iso_shape() {
        assert!(valid_date("2026-12-02"));
        assert!(!valid_date("2026-12-2"));
        assert!(!valid_date("yesterday"));
    }
}
