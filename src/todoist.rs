//! The human inbox: one Todoist project, through the Todoist API v1, per ADR-1200.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use ureq::Agent;

/// Todoist takes an attachment of this size or less.
pub const ATTACHMENT_LIMIT: u64 = 5 * 1024 * 1024;

pub struct Todoist {
    api: String,
    token: String,
    agent: Agent,
}

enum Body<'a> {
    None,
    Json(&'a Value),
    Multipart(&'a str, Vec<u8>),
}

impl Todoist {
    pub fn new(api: &str, token: String) -> Self {
        let agent: Agent = Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(4)))
            .timeout_global(Some(Duration::from_secs(60)))
            .http_status_as_error(false)
            .build()
            .into();
        Self {
            api: api.trim_end_matches('/').to_owned(),
            token,
            agent,
        }
    }

    /// Sends one request. Only a request that never reached the server is sent again, so no write runs twice.
    fn send(&self, method: &str, path: &str, body: &Body<'_>) -> Result<Value> {
        let url = format!("{}{path}", self.api);
        let auth = format!("Bearer {}", self.token);
        let mut last = None;
        for _ in 0..5 {
            let result = match (method, body) {
                ("GET", _) => self.agent.get(&url).header("Authorization", &auth).call(),
                ("POST", Body::None) => self
                    .agent
                    .post(&url)
                    .header("Authorization", &auth)
                    .send_empty(),
                ("POST", Body::Json(v)) => self
                    .agent
                    .post(&url)
                    .header("Authorization", &auth)
                    .send_json(v),
                ("POST", Body::Multipart(boundary, bytes)) => self
                    .agent
                    .post(&url)
                    .header("Authorization", &auth)
                    .header(
                        "Content-Type",
                        &format!("multipart/form-data; boundary={boundary}"),
                    )
                    .send(&bytes[..]),
                _ => bail!("tabflow sends no {method} request"),
            };
            match result {
                Ok(mut response) => {
                    let status = response.status().as_u16();
                    let text = response.body_mut().read_to_string()?;
                    if !(200..300).contains(&status) {
                        bail!("Todoist answered {status} to {method} {path}: {text}");
                    }
                    if text.trim().is_empty() {
                        return Ok(Value::Null);
                    }
                    return serde_json::from_str(&text)
                        .with_context(|| format!("Todoist gave no valid JSON for {path}"));
                }
                Err(e @ (ureq::Error::ConnectionFailed | ureq::Error::HostNotFound)) => {
                    last = Some(e);
                }
                Err(e) => return Err(e).with_context(|| format!("{method} {path} failed")),
            }
        }
        Err(last.map_or_else(
            || anyhow::anyhow!("{method} {path} failed"),
            anyhow::Error::from,
        ))
        .with_context(|| format!("{method} {path} reached no Todoist server in five tries"))
    }

    pub fn get(&self, path: &str) -> Result<Value> {
        self.send("GET", path, &Body::None)
    }

    pub fn post(&self, path: &str, body: &Value) -> Result<Value> {
        self.send("POST", path, &Body::Json(body))
    }

    /// Every result of a paged GET, across all pages.
    pub fn all(&self, path: &str) -> Result<Vec<Value>> {
        let sep = if path.contains('?') { '&' } else { '?' };
        let mut out = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let page_path = match &cursor {
                Some(c) => format!("{path}{sep}limit=200&cursor={c}"),
                None => format!("{path}{sep}limit=200"),
            };
            let page = self.get(&page_path)?;
            if let Some(results) = page["results"].as_array() {
                out.extend(results.iter().cloned());
            }
            match page["next_cursor"].as_str() {
                Some(c) if !c.is_empty() => cursor = Some(c.to_owned()),
                _ => return Ok(out),
            }
        }
    }

    /// The ID of the project with this name. The Todoist inbox never counts.
    pub fn project_id(&self, name: &str) -> Result<Option<String>> {
        Ok(self
            .all("/projects")?
            .into_iter()
            .find(|p| p["name"] == name && p["inbox_project"] != true)
            .and_then(|p| id(&p["id"])))
    }

    pub fn require_project(&self, name: &str) -> Result<String> {
        self.project_id(name)?
            .with_context(|| format!("Todoist has no project {name}. Run tabflow setup"))
    }

    /// The open top-level tasks of a project, in their order.
    pub fn tasks(&self, project: &str) -> Result<Vec<Value>> {
        let mut tasks: Vec<Value> = self
            .all(&format!("/tasks?project_id={project}"))?
            .into_iter()
            .filter(|t| t["parent_id"].is_null())
            .collect();
        tasks.sort_by_key(|t| t["child_order"].as_i64().unwrap_or(0));
        Ok(tasks)
    }

    /// Uploads a file and returns the attachment that a comment takes.
    pub fn upload(&self, file: &Path) -> Result<Value> {
        let size = std::fs::metadata(file)
            .with_context(|| format!("{} is not a file", file.display()))?
            .len();
        if size > ATTACHMENT_LIMIT {
            bail!(
                "{} is {size} bytes, and Todoist takes 5 MB or less",
                file.display()
            );
        }
        let bytes = std::fs::read(file)?;
        let name = file
            .file_name()
            .and_then(|n| n.to_str())
            .context("the file has no name")?
            .replace('"', "");
        let boundary = "tabflow-attachment-boundary";
        let mut body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice(&bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        self.send("POST", "/uploads", &Body::Multipart(boundary, body))
    }
}

/// An ID of Todoist, which the API gives as a string or a number.
pub fn id(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// The due date of a task, for output.
pub fn due(task: &Value) -> Option<String> {
    task["due"]["datetime"]
        .as_str()
        .or_else(|| task["due"]["date"].as_str())
        .map(str::to_owned)
}

/// A task links an issue when a word of its description is the exact issue URL.
pub fn links(task: &Value, url: &str) -> bool {
    task["description"].as_str().is_some_and(|d| {
        d.split_whitespace()
            .any(|w| w.trim_end_matches(['.', ',', ')', '>']) == url)
    })
}

pub fn task_body(text: &str, description: &str, project: &str, label: &str) -> Value {
    json!({ "content": text, "description": description, "project_id": project, "labels": [label] })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_matches_the_whole_url_only() {
        let task = json!({ "description": "See https://github.com/me/x/issues/12." });
        assert!(links(&task, "https://github.com/me/x/issues/12"));
        assert!(!links(&task, "https://github.com/me/x/issues/1"));
    }

    #[test]
    fn an_id_is_read_from_a_string_or_a_number() {
        assert_eq!(id(&json!("abc")).as_deref(), Some("abc"));
        assert_eq!(id(&json!(42)).as_deref(), Some("42"));
        assert_eq!(id(&json!(null)), None);
    }
}
