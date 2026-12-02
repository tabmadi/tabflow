//! A reference to one issue: `#3` in the current repo, `repo#3` under the board owner, or `owner/repo#3`.

use std::fmt;
use std::process::Command;

use anyhow::{Context, Result, bail};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub owner: String,
    pub repo: String,
    pub number: u64,
}

impl Issue {
    pub fn url(&self) -> String {
        format!(
            "https://github.com/{}/{}/issues/{}",
            self.owner, self.repo, self.number
        )
    }

    pub fn slug(&self) -> String {
        format!("{}/{}", self.owner, self.repo)
    }

    /// Reads an issue URL of GitHub, such as the content URL of a board item.
    pub fn from_url(url: &str) -> Option<Self> {
        let rest = url.strip_prefix("https://github.com/")?;
        let mut parts = rest.split('/');
        let owner = parts.next()?;
        let repo = parts.next()?;
        let kind = parts.next()?;
        let number = parts.next()?.parse().ok()?;
        if kind != "issues" || parts.next().is_some() {
            return None;
        }
        Some(Self {
            owner: owner.into(),
            repo: repo.into(),
            number,
        })
    }

    /// The short form for output: `repo#3` under the board owner, else `owner/repo#3`.
    pub fn short(&self, board_owner: &str) -> String {
        if self.owner == board_owner {
            format!("{}#{}", self.repo, self.number)
        } else {
            self.to_string()
        }
    }
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}#{}", self.owner, self.repo, self.number)
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Parses a ref. `current` gives the owner and the repo of the working directory, for `#3`.
pub fn parse(
    text: &str,
    board_owner: &str,
    current: impl FnOnce() -> Result<(String, String)>,
) -> Result<Issue> {
    let Some((left, number)) = text.rsplit_once('#') else {
        bail!("`{text}` is not a ref. Write #3, repo#3, or owner/repo#3");
    };
    let number: u64 = number
        .parse()
        .ok()
        .filter(|n| *n > 0)
        .with_context(|| format!("`{text}` has no issue number after #"))?;
    let (owner, repo) = match left.split_once('/') {
        None if left.is_empty() => current()?,
        None => (board_owner.to_owned(), left.to_owned()),
        Some((o, r)) => (o.to_owned(), r.to_owned()),
    };
    if !valid_name(&owner) || !valid_name(&repo) {
        bail!("`{text}` names no valid owner and repo");
    }
    Ok(Issue {
        owner,
        repo,
        number,
    })
}

/// The owner and the repo of the `origin` remote of the working directory, when it is on GitHub.
pub fn current_repo() -> Result<(String, String)> {
    let out = Command::new("git")
        .args(["remote", "get-url", "origin"])
        .output()
        .context("cannot run git")?;
    if !out.status.success() {
        bail!("this folder has no git remote named origin, so #N names no repo");
    }
    let url = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    from_remote(&url).with_context(|| format!("the remote {url} is not a GitHub repo"))
}

fn from_remote(url: &str) -> Option<(String, String)> {
    let rest = url
        .strip_prefix("git@github.com:")
        .or_else(|| url.strip_prefix("https://github.com/"))
        .or_else(|| url.strip_prefix("ssh://git@github.com/"))?;
    let rest = rest.trim_end_matches('/').trim_end_matches(".git");
    let (owner, repo) = rest.split_once('/')?;
    (valid_name(owner) && valid_name(repo)).then(|| (owner.to_owned(), repo.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here() -> (String, String) {
        ("me".into(), "here".into())
    }

    #[test]
    fn a_ref_names_its_repo_in_three_forms() {
        assert_eq!(
            parse("#3", "boss", || Ok(here())).unwrap().to_string(),
            "me/here#3"
        );
        assert_eq!(
            parse("tools#4", "boss", || Ok(here())).unwrap().to_string(),
            "boss/tools#4"
        );
        assert_eq!(
            parse("other/x#5", "boss", || Ok(here()))
                .unwrap()
                .to_string(),
            "other/x#5"
        );
    }

    #[test]
    fn a_bad_ref_is_an_error() {
        for bad in ["3", "repo#", "repo#0", "a b#1", "#x"] {
            assert!(parse(bad, "boss", || Ok(here())).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_remote_gives_the_owner_and_the_repo() {
        for url in [
            "git@github.com:me/here.git",
            "https://github.com/me/here",
            "ssh://git@github.com/me/here.git",
        ] {
            assert_eq!(from_remote(url), Some(("me".into(), "here".into())));
        }
        assert_eq!(from_remote("https://example.com/me/here"), None);
    }

    #[test]
    fn an_issue_url_round_trips() {
        let i = Issue::from_url("https://github.com/me/here/issues/12").unwrap();
        assert_eq!(i.url(), "https://github.com/me/here/issues/12");
        assert!(Issue::from_url("https://github.com/me/here/pull/12").is_none());
    }
}
