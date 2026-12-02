//! The settings of tabflow: one file for the user, and an optional file in each repo, per ADR-1300.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Config {
    pub board: Board,
    pub todoist: Todoist,
    /// The Todoist label of each repo and its color, which `setup` creates.
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Board {
    /// The user or the organization that owns the GitHub Project, and the default owner of a repo in a ref.
    pub owner: String,
    pub number: u32,
    #[serde(default = "default_field")]
    pub field: String,
    #[serde(default)]
    pub statuses: Statuses,
    /// The most items that one read of the board takes. A board that reaches it is an error, never a silent cut.
    #[serde(default = "default_limit")]
    pub limit: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Statuses {
    pub inbox: String,
    pub ready: String,
    pub progress: String,
    pub waiting: String,
    pub done: String,
}

impl Default for Statuses {
    fn default() -> Self {
        Self {
            inbox: "Inbox".into(),
            ready: "Ready".into(),
            progress: "In progress".into(),
            waiting: "Waiting".into(),
            done: "Done".into(),
        }
    }
}

impl Statuses {
    pub fn all(&self) -> [&str; 5] {
        [
            &self.inbox,
            &self.ready,
            &self.progress,
            &self.waiting,
            &self.done,
        ]
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Todoist {
    pub project: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default = "default_api")]
    pub api: String,
    #[serde(default = "default_token_env")]
    pub token_env: String,
    #[serde(default)]
    pub token_file: Option<String>,
    #[serde(default = "default_lang")]
    pub lang: String,
}

/// The optional `.config/tabflow.toml` of a repo.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Repo {
    /// The Todoist label of the repo, when it is not the name of the repo.
    pub label: Option<String>,
}

fn default_field() -> String {
    "Status".into()
}

fn default_limit() -> u32 {
    5000
}

fn default_api() -> String {
    "https://api.todoist.com/api/v1".into()
}

fn default_token_env() -> String {
    "TODOIST_TOKEN".into()
}

fn default_lang() -> String {
    "en".into()
}

/// `TABFLOW_CONFIG`, then `$XDG_CONFIG_HOME/tabflow/config.toml`, then `~/.config/tabflow/config.toml`.
pub fn path() -> Result<PathBuf> {
    if let Some(p) = env::var_os("TABFLOW_CONFIG") {
        return Ok(PathBuf::from(p));
    }
    if let Some(dir) = env::var_os("XDG_CONFIG_HOME") {
        return Ok(Path::new(&dir).join("tabflow/config.toml"));
    }
    let home = env::var_os("HOME").context("HOME is not set, so the config file has no path")?;
    Ok(Path::new(&home).join(".config/tabflow/config.toml"))
}

pub fn load() -> Result<Config> {
    let p = path()?;
    let text = fs::read_to_string(&p).with_context(|| {
        format!(
            "cannot read {}. The README shows a minimal config",
            p.display()
        )
    })?;
    toml::from_str(&text).with_context(|| format!("{} is not a valid config", p.display()))
}

pub fn load_repo(root: &Path) -> Result<Repo> {
    let p = root.join(".config/tabflow.toml");
    match fs::read_to_string(&p) {
        Ok(text) => toml::from_str(&text).with_context(|| format!("{} is not valid", p.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Repo::default()),
        Err(e) => Err(e).with_context(|| format!("cannot read {}", p.display())),
    }
}

impl Todoist {
    /// The token comes from the environment variable, or else from the file. It never comes from a repo.
    pub fn token(&self) -> Result<String> {
        if let Ok(t) = env::var(&self.token_env)
            && !t.trim().is_empty()
        {
            return Ok(t.trim().to_owned());
        }
        if let Some(file) = &self.token_file {
            let p = expand(file)?;
            let t = fs::read_to_string(&p)
                .with_context(|| format!("cannot read the token file {}", p.display()))?;
            if !t.trim().is_empty() {
                return Ok(t.trim().to_owned());
            }
        }
        bail!(
            "no Todoist token: set {} or todoist.token-file",
            self.token_env
        )
    }
}

fn expand(path: &str) -> Result<PathBuf> {
    if let Some(rest) = path.strip_prefix("~/") {
        let home = env::var_os("HOME").context("HOME is not set")?;
        return Ok(Path::new(&home).join(rest));
    }
    Ok(PathBuf::from(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minimal_config_takes_the_defaults() {
        let c: Config = toml::from_str(
            "[board]\nowner = \"me\"\nnumber = 2\n[todoist]\nproject = \"Agenda\"\n",
        )
        .unwrap();
        assert_eq!(c.board.field, "Status");
        assert_eq!(c.board.statuses.progress, "In progress");
        assert_eq!(c.board.limit, 5000);
        assert_eq!(c.todoist.token_env, "TODOIST_TOKEN");
    }

    #[test]
    fn an_unknown_key_is_an_error() {
        let c: Result<Config, _> = toml::from_str(
            "[board]\nowner = \"me\"\nnumber = 2\ncolour = 1\n[todoist]\nproject = \"A\"\n",
        );
        assert!(c.is_err());
    }
}
