//! Runs the tabflow binary against a fake `gh` on `PATH` and a local stub of the Todoist API.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};
use std::thread;

const FAKE_GH: &str = r#"#!/bin/sh
echo "$*" >> "$FAKE_GH_DIR/log"
case "$1 $2" in
"project item-list") cat "$FAKE_GH_DIR/items.json" ;;
"project item-add") echo '{"id":"ADDED"}' ;;
"project view") echo '{"id":"PROJ"}' ;;
"project field-list") echo '{"fields":[{"id":"F1","name":"Status","options":[{"id":"O-inbox","name":"Inbox"},{"id":"O-ready","name":"Ready"},{"id":"O-prog","name":"In progress"},{"id":"O-wait","name":"Waiting"},{"id":"O-done","name":"Done"}]}]}' ;;
"project item-edit") echo '{}' ;;
"issue view") cat "$FAKE_GH_DIR/issue.json" ;;
"issue create") cat > "$FAKE_GH_DIR/created-body"; echo "https://github.com/boss/tools/issues/9" ;;
"issue comment") cat > "$FAKE_GH_DIR/comment-body" ;;
"issue close") ;;
"search issues") echo '[]' ;;
*) echo "unknown: $*" >&2; exit 1 ;;
esac
"#;

const ITEMS: &str = r#"{"items":[
{"id":"I1","status":"Ready","title":"First","content":{"url":"https://github.com/boss/tools/issues/1"}},
{"id":"I2","status":"In progress","title":"Second","content":{"url":"https://github.com/boss/tools/issues/12"}},
{"id":"I3","status":"Waiting","title":"Third","content":{"url":"https://github.com/other/app/issues/3"}},
{"id":"I4","status":"Inbox","title":"A draft","content":{}}
]}"#;

const ISSUE: &str = r#"{"title":"First","state":"OPEN","labels":[{"name":"bug"}],"body":"The body.","comments":[{"createdAt":"2026-12-01T10:00:00Z","author":{"login":"me"},"body":"A comment."}]}"#;

/// One request that the stub received: the method, the path, and the body.
type Seen = Arc<Mutex<Vec<(String, String, String)>>>;

struct Stub {
    url: String,
    seen: Seen,
}

fn respond(method: &str, path: &str) -> String {
    let route = path.split('?').next().unwrap_or(path);
    match (method, route) {
        ("GET", "/projects") => r#"{"results":[{"id":"P0","name":"Inbox","inbox_project":true},{"id":"P1","name":"Agenda","inbox_project":false}],"next_cursor":null}"#.into(),
        ("GET", "/tasks") => r#"{"results":[
            {"id":"T1","content":"Reply to the first","description":"https://github.com/boss/tools/issues/1","parent_id":null,"child_order":1,"due":{"date":"2026-12-05"}},
            {"id":"T2","content":"Reply to the twelfth","description":"https://github.com/boss/tools/issues/12","parent_id":null,"child_order":2}
        ],"next_cursor":null}"#.into(),
        ("POST", "/tasks") => r#"{"id":"T9","content":"Send the reply","due":{"date":"2026-12-09"}}"#.into(),
        ("GET", "/tasks/T5") => r#"{"id":"T5","project_id":"ELSEWHERE"}"#.into(),
        _ => "{}".into(),
    }
}

fn read_request(reader: &mut BufReader<std::net::TcpStream>) -> Option<(String, String, String)> {
    let mut line = String::new();
    if reader.read_line(&mut line).ok()? == 0 {
        return None;
    }
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_owned();
    let path = parts.next()?.to_owned();
    let mut headers = HashMap::new();
    loop {
        let mut h = String::new();
        reader.read_line(&mut h).ok()?;
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }
    let len: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; len];
    reader.read_exact(&mut body).ok()?;
    Some((method, path, String::from_utf8_lossy(&body).into_owned()))
}

fn stub() -> Stub {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen: Seen = Arc::default();
    let log = Arc::clone(&seen);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let log = Arc::clone(&log);
            thread::spawn(move || {
                let mut writer = stream.try_clone().unwrap();
                let mut reader = BufReader::new(stream);
                while let Some((method, path, body)) = read_request(&mut reader) {
                    let answer = respond(&method, &path);
                    log.lock().unwrap().push((method, path, body));
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{answer}",
                        answer.len()
                    );
                    if writer.write_all(reply.as_bytes()).is_err() {
                        return;
                    }
                }
            });
        }
    });
    Stub { url, seen }
}

struct Env {
    dir: PathBuf,
    stub: Stub,
}

fn env(limit: u32) -> Env {
    let dir = std::env::temp_dir().join(format!(
        "tabflow-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(dir.join("bin")).unwrap();
    let gh = dir.join("bin/gh");
    fs::write(&gh, FAKE_GH).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fs::write(dir.join("items.json"), ITEMS).unwrap();
    fs::write(dir.join("issue.json"), ISSUE).unwrap();
    let stub = stub();
    fs::write(
        dir.join("config.toml"),
        format!(
            "[board]\nowner = \"boss\"\nnumber = 1\nlimit = {limit}\n\n[todoist]\nproject = \"Agenda\"\napi = \"{}\"\n",
            stub.url
        ),
    )
    .unwrap();
    Env { dir, stub }
}

impl Env {
    fn run(&self, args: &[&str]) -> Output {
        let path = format!(
            "{}:{}",
            self.dir.join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        Command::new(env!("CARGO_BIN_EXE_tabflow"))
            .args(args)
            .current_dir(&self.dir)
            .env("PATH", path)
            .env("FAKE_GH_DIR", &self.dir)
            .env("TABFLOW_CONFIG", self.dir.join("config.toml"))
            .env("TODOIST_TOKEN", "test-token")
            .output()
            .unwrap()
    }

    fn gh_log(&self) -> String {
        fs::read_to_string(self.dir.join("log")).unwrap_or_default()
    }

    fn seen(&self) -> Vec<(String, String, String)> {
        self.stub.seen.lock().unwrap().clone()
    }
}

fn stdout(o: &Output) -> String {
    assert!(
        o.status.success(),
        "tabflow failed: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    assert!(!o.status.success(), "tabflow passed, and it must fail");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn list_prints_the_issues_of_the_board_in_order() {
    let e = env(100);
    let out = stdout(&e.run(&["list"]));
    assert_eq!(
        out,
        "tools#1  Ready  First\ntools#12  In progress  Second\nother/app#3  Waiting  Third\n"
    );
    assert_eq!(
        stdout(&e.run(&["list", "Waiting"])),
        "other/app#3  Waiting  Third\n"
    );
    assert!(stderr(&e.run(&["list", "Later"])).contains("Later is not a status"));
}

#[test]
fn a_board_at_the_read_limit_is_an_error() {
    let e = env(4);
    assert!(stderr(&e.run(&["list"])).contains("Raise board.limit"));
}

#[test]
fn show_lists_only_the_tasks_that_link_the_exact_issue() {
    let e = env(100);
    let out = stdout(&e.run(&["show", "tools#1"]));
    assert!(out.starts_with("tools#1 First  [OPEN] @bug\n\nThe body."));
    assert!(out.contains("--- comment 2026-12-01 by me\nA comment."));
    assert!(out.contains("- T1 Reply to the first, due 2026-12-05"));
    assert!(!out.contains("twelfth"));
}

#[test]
fn next_shows_the_issue_in_progress() {
    let e = env(100);
    let out = stdout(&e.run(&["next"]));
    assert!(out.starts_with("(In progress)\ntools#12 First"));
}

#[test]
fn ask_files_a_task_that_links_the_issue_and_moves_it_to_waiting() {
    let e = env(100);
    let out = stdout(&e.run(&["ask", "tools#1", "Send the reply", "monday"]));
    assert!(out.contains("T9 is in Agenda, due 2026-12-09: Send the reply"));
    assert!(out.contains("tools#1 is in Waiting"));
    let posted = e
        .seen()
        .into_iter()
        .find(|(m, p, _)| m == "POST" && p == "/tasks")
        .expect("a task was posted");
    let body: serde_json::Value = serde_json::from_str(&posted.2).unwrap();
    assert_eq!(
        body["description"],
        "https://github.com/boss/tools/issues/1"
    );
    assert_eq!(body["project_id"], "P1");
    assert_eq!(body["labels"][0], "tools");
    assert_eq!(body["due_string"], "monday");
    assert!(e.gh_log().contains("--single-select-option-id O-wait"));
}

#[test]
fn ask_with_no_when_files_a_task_due_today() {
    let e = env(100);
    e.run(&["ask", "tools#1", "Send the reply"]);
    let posted = e
        .seen()
        .into_iter()
        .find(|(m, p, _)| m == "POST" && p == "/tasks")
        .expect("a task was posted");
    let body: serde_json::Value = serde_json::from_str(&posted.2).unwrap();
    assert_eq!(body["due_string"], "today");
}

#[test]
fn attach_refuses_a_file_over_the_limit_before_any_request() {
    let e = env(100);
    let big = e.dir.join("big.bin");
    fs::write(&big, vec![0_u8; 5 * 1024 * 1024 + 1]).unwrap();
    let err = stderr(&e.run(&["attach", "T1", big.to_str().unwrap()]));
    assert!(err.contains("Todoist takes 5 MB or less"));
    assert!(
        !e.seen()
            .iter()
            .any(|(m, p, _)| m == "POST" && p == "/uploads")
    );
}

#[test]
fn edit_refuses_a_task_outside_the_project() {
    let e = env(100);
    assert!(stderr(&e.run(&["edit", "T5", "New text"])).contains("is not in Agenda"));
    assert!(
        !e.seen()
            .iter()
            .any(|(m, p, _)| m == "POST" && p == "/tasks/T5")
    );
}

#[test]
fn propose_files_the_brief_and_puts_the_issue_in_the_inbox() {
    let e = env(100);
    let brief = e.dir.join("brief.md");
    fs::write(&brief, "## Goal\n\nShip it.\n").unwrap();
    let out = stdout(&e.run(&[
        "propose",
        "tools",
        "Ship it",
        brief.to_str().unwrap(),
        "feature",
    ]));
    assert!(out.contains("tools#9 is in Inbox"));
    assert_eq!(
        fs::read_to_string(e.dir.join("created-body")).unwrap(),
        "## Goal\n\nShip it.\n"
    );
    let log = e.gh_log();
    assert!(
        log.contains("issue create -R boss/tools --title Ship it --body-file - --label feature")
    );
    assert!(
        log.contains(
            "project item-add 1 --owner boss --url https://github.com/boss/tools/issues/9"
        )
    );
}

#[test]
fn checkpoint_and_done_write_the_issue() {
    let e = env(100);
    let note = e.dir.join("note.md");
    fs::write(&note, "State: tested.\n").unwrap();
    stdout(&e.run(&["checkpoint", "tools#1", note.to_str().unwrap()]));
    let body = fs::read_to_string(e.dir.join("comment-body")).unwrap();
    assert!(body.starts_with("## Checkpoint 20"));
    assert!(body.ends_with("\n\nState: tested.\n"));
    stdout(&e.run(&["done", "tools#1", "abc123", "def456"]));
    let log = e.gh_log();
    assert!(log.contains("issue close 1 -R boss/tools --comment Done. Commits: abc123 def456"));
    assert!(log.contains("--single-select-option-id O-done"));
}

#[test]
fn a_bad_ref_is_an_error() {
    let e = env(100);
    assert!(stderr(&e.run(&["show", "tools"])).contains("is not a ref"));
}
