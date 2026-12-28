use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};
struct App(tempfile::TempDir);
impl App {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_garona-cli"));
        c.arg("--data-dir")
            .arg(self.0.path())
            .args(args)
            .arg("--json");
        c
    }
    fn call(&self, args: &[&str], input: Value, code: i32) -> Value {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        if !input.is_null() {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(input.to_string().as_bytes())
                .unwrap();
        }
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?}: {out:?}");
        serde_json::from_slice(if code == 0 { &out.stdout } else { &out.stderr }).unwrap()
    }
    fn ok(&self, args: &[&str]) -> Value {
        self.call(args, Value::Null, 0)
    }
}
fn id(v: &Value) -> &str {
    v["id"].as_str().unwrap()
}

#[test]
fn lifecycle_and_persistence() {
    let a = App::new();
    let item=a.call(&["todo","add","--stdin"],json!({"title":"  周报 ","description":"## 工作\n- [ ] 汇总","priority":"high","tags":["工作","工作"],"scheduled":"2026-05-01","due":"2026-05-03T00:00:00+08:00"}),0);
    let i = id(&item);
    assert_eq!(item["title"], "周报");
    assert_eq!(item["due"], "2026-05-02T16:00:00Z");
    assert_eq!(item["tags"], json!(["工作"]));
    a.ok(&[
        "todo",
        "update",
        i,
        "--revision",
        "1",
        "--status",
        "waiting",
        "--status-note",
        "等审批",
    ]);
    let list = a.ok(&[
        "todo",
        "list",
        "--view",
        "waiting",
        "--query",
        "审批",
        "--priority",
        "high",
        "--tag",
        "工作",
    ]);
    assert_eq!(list[0]["id"], i);
    let done = a.ok(&["todo", "complete", i, "--revision", "2"]);
    assert!(done["completedAt"].is_string());
    assert_eq!(a.ok(&["todo", "list"]), json!([]));
    let reopened = a.ok(&["todo", "reopen", i, "--revision", "3"]);
    assert!(reopened["completedAt"].is_null());
    let updated = a.call(
        &["todo", "update", i, "--revision", "4", "--stdin"],
        json!({"due":null,"statusNote":null}),
        0,
    );
    assert!(updated["due"].is_null());
    assert_eq!(updated["scheduled"], "2026-05-01");
    let cancelled = a.ok(&["todo", "cancel", i, "--revision", "5"]);
    assert!(cancelled["cancelledAt"].is_string());
    a.ok(&["todo", "delete", i, "--revision", "6"]);
    assert_eq!(
        a.call(&["todo", "get", i], Value::Null, 3)["code"],
        "NOT_FOUND"
    );
}

#[test]
fn parent_rules_and_order() {
    let a = App::new();
    let p = a.ok(&["todo", "add", "parent"]);
    let x = a.ok(&["todo", "add", "x", "--parent-id", id(&p)]);
    let y = a.ok(&["todo", "add", "y", "--parent-id", id(&p)]);
    a.call(
        &["todo", "add", "nested", "--parent-id", id(&x)],
        Value::Null,
        2,
    );
    a.call(
        &[
            "todo",
            "move",
            id(&p),
            "--revision",
            "1",
            "--parent-id",
            id(&x),
        ],
        Value::Null,
        2,
    );
    a.ok(&[
        "todo",
        "move",
        id(&y),
        "--revision",
        "1",
        "--before",
        id(&x),
    ]);
    assert_eq!(
        a.ok(&["todo", "list", "--parent-id", id(&p)])[0]["title"],
        "y"
    );
    a.call(
        &["todo", "complete", id(&p), "--revision", "1"],
        Value::Null,
        2,
    );
    a.ok(&[
        "todo",
        "complete",
        id(&p),
        "--revision",
        "1",
        "--confirm-open-children",
    ]);
    a.ok(&["todo", "delete", id(&p), "--revision", "2"]);
    assert!(a.ok(&["todo", "get", id(&x)])["parentId"].is_null());
    a.ok(&[
        "todo",
        "move",
        id(&x),
        "--revision",
        "2",
        "--before",
        id(&y),
    ]);
    assert_eq!(a.ok(&["todo", "list"])[0]["title"], "x");
    a.ok(&[
        "todo",
        "move",
        id(&y),
        "--revision",
        "3",
        "--parent-id",
        id(&x),
    ]);
    a.ok(&[
        "todo",
        "delete",
        id(&x),
        "--revision",
        "3",
        "--delete-children",
    ]);
    assert_eq!(a.ok(&["todo", "list"]), json!([]));
}
#[test]
fn organization() {
    let a = App::new();
    let g = a.ok(&["group", "add", "工作"]);
    let h = a.ok(&["group", "add", "其他"]);
    a.ok(&[
        "group",
        "move",
        id(&h),
        "--before",
        id(&g),
        "--revision",
        "1",
    ]);
    assert_eq!(a.ok(&["group", "list"])[0]["name"], "其他");
    let t = a.ok(&[
        "todo",
        "add",
        "示例",
        "--group-id",
        id(&g),
        "--tag",
        "review",
    ]);
    let child = a.ok(&["todo", "add", "子项", "--parent-id", id(&t)]);
    assert_eq!(child["groupId"], id(&g));
    a.ok(&["tag", "rename", "review", "评审"]);
    assert_eq!(a.ok(&["todo", "get", id(&t)])["tags"], json!(["评审"]));
    a.ok(&["tag", "delete", "评审"]);
    a.ok(&["group", "delete", id(&g), "--revision", "1"]);
    let result = a.ok(&["todo", "get", id(&t)]);
    assert!(result["groupId"].is_null());
    assert_eq!(result["revision"], 4);
    assert_eq!(result["tags"], json!([]));
}
#[test]
fn simultaneous_writers() {
    let a = App::new();
    let t = a.ok(&["todo", "add", "first"]);
    let mut writers = vec![];
    for title in ["A", "B"] {
        writers.push(
            a.command(&[
                "todo",
                "update",
                id(&t),
                "--title",
                title,
                "--revision",
                "1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
        );
    }
    let mut out: Vec<_> = writers
        .into_iter()
        .map(|w| w.wait_with_output().unwrap())
        .collect();
    out.sort_by_key(|o| o.status.code());
    assert!(out[0].status.success());
    assert_eq!(out[1].status.code(), Some(4));
    assert_eq!(
        serde_json::from_slice::<Value>(&out[1].stderr).unwrap()["code"],
        "CONFLICT"
    );
    assert_eq!(
        a.ok(&["todo", "get", id(&t)]),
        serde_json::from_slice::<Value>(&out[0].stdout).unwrap()
    );
}
#[test]
fn invalid_input_is_atomic() {
    let a = App::new();
    for patch in [
        json!({"title":" "}),
        json!({"title":"x","revision":1}),
        json!({"title":"x","due":"2025-02-29"}),
        json!({"title":"x","status":"unknown"}),
    ] {
        assert_eq!(
            a.call(&["todo", "add", "--stdin"], patch, 2)["code"],
            "INVALID_INPUT"
        );
    }
    assert_eq!(a.ok(&["todo", "list"]), json!([]));
}

#[test]
fn portable_directory_can_move() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("portable");
    let moved = root.path().join("移动后");
    let file = format!("garona-cli{}", std::env::consts::EXE_SUFFIX);
    std::fs::create_dir(&dir).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_garona-cli"), dir.join(&file)).unwrap();
    std::fs::write(dir.join("portable.flag"), "").unwrap();
    let run = |path: &std::path::Path, args: &[&str]| {
        let out = Command::new(path.join(&file))
            .current_dir(root.path())
            .env("LOCALAPPDATA", root.path())
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let item = run(&dir, &["todo", "add", "便携测试"]);
    assert!(dir.join("data/garona.db").exists());
    std::fs::rename(&dir, &moved).unwrap();
    assert_eq!(run(&moved, &["todo", "get", id(&item)]), item);
    assert!(!root.path().join("Garona").exists());
}

#[test]
fn open_reader_detects_cli_commit() {
    let app = App::new();
    let mut reader = garona_core::Database::open(app.0.path()).unwrap();
    let initial = reader.data_version().unwrap();
    app.ok(&["todo", "list"]);
    assert_eq!(initial, reader.data_version().unwrap());
    app.ok(&["todo", "add", "来自 CLI"]);
    assert_ne!(initial, reader.data_version().unwrap());
    assert_eq!(reader.read().unwrap().todos()[0].title, "来自 CLI");
}

#[test]
fn skill_prints_embedded_markdown_without_storage() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("unused");
    let out = Command::new(env!("CARGO_BIN_EXE_garona-cli"))
        .current_dir(root.path())
        .arg("--data-dir")
        .arg(&dir)
        .arg("skill")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, include_bytes!("../SKILL.md"));
    assert!(!dir.exists());
}
