use clap::{Args, Parser, Subcommand};
use garona_core::*;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Parser)]
#[command(name = "garona-cli", version)]
struct Cli {
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    cmd: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    /// 输出供 Agent 阅读的 Garona 使用指南（Markdown，无需打开数据库）
    Skill,
    #[command(subcommand)]
    Todo(Task),
    #[command(subcommand)]
    Group(Groups),
    #[command(subcommand)]
    Tag(Tags),
}
#[derive(Args)]
struct Target {
    id: Uuid,
    #[arg(long)]
    revision: u64,
}
impl Target {
    fn key(&self) -> Option<(Uuid, u64)> {
        Some((self.id, self.revision))
    }
}

#[derive(Args, Serialize)]
#[serde(rename_all = "camelCase")]
struct Fields {
    #[arg(long)]
    title: Option<String>,
    #[arg(long)]
    description: Option<String>,
    #[arg(long)]
    status: Option<String>,
    #[arg(long)]
    status_note: Option<String>,
    #[arg(long)]
    priority: Option<String>,
    #[arg(long)]
    group_id: Option<Uuid>,
    #[arg(long)]
    parent_id: Option<Uuid>,
    #[arg(long)]
    scheduled: Option<String>,
    #[arg(long)]
    due: Option<String>,
    #[arg(long = "tag")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tags: Vec<String>,
    #[arg(long)]
    #[serde(skip)]
    stdin: bool,
}
impl Fields {
    fn patch(&self, title: Option<String>) -> Result<Value> {
        let mut fields = json!(self);
        let map = fields.as_object_mut().unwrap();
        map.retain(|_, v| !v.is_null());
        if let Some(title) = title
            && map.insert("title".into(), json!(title)).is_some()
        {
            return Err(Error::Invalid("重复标题".into()));
        }
        if self.stdin {
            if !map.is_empty() {
                return Err(Error::Invalid("--stdin 不能与字段参数混用".into()));
            }
            fields = serde_json::from_reader(std::io::stdin().lock())
                .map_err(|e| Error::Invalid(e.to_string()))?;
        }
        if fields.as_object().is_none_or(|m| m.is_empty()) {
            return Err(Error::Invalid("请提供待办字段".into()));
        }
        Ok(fields)
    }
}
#[derive(Subcommand)]
enum Task {
    Add {
        title_text: Option<String>,
        #[command(flatten)]
        fields: Box<Fields>,
    },
    Get {
        id: Uuid,
    },
    List {
        #[arg(long,value_parser=["all","today","upcoming","overdue","waiting","ungrouped","completed","cancelled"])]
        view: Option<String>,
        #[arg(long)]
        query: Option<String>,
        #[arg(long)]
        tag: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        priority: Option<String>,
        #[arg(long)]
        group_id: Option<Uuid>,
        #[arg(long)]
        parent_id: Option<Uuid>,
    },
    Update {
        #[command(flatten)]
        target: Target,
        #[command(flatten)]
        fields: Box<Fields>,
        #[arg(long)]
        confirm_open_children: bool,
    },
    Complete {
        #[command(flatten)]
        target: Target,
        #[arg(long)]
        confirm_open_children: bool,
    },
    Cancel {
        #[command(flatten)]
        target: Target,
        #[arg(long)]
        confirm_open_children: bool,
    },
    Reopen(Target),
    Move {
        #[command(flatten)]
        target: Target,
        #[arg(long)]
        before: Option<Uuid>,
        #[arg(long)]
        group_id: Option<Uuid>,
        #[arg(long)]
        parent_id: Option<Uuid>,
        #[arg(long, conflicts_with = "group_id")]
        ungroup: bool,
        #[arg(long, conflicts_with = "parent_id")]
        promote: bool,
    },
    Delete {
        #[command(flatten)]
        target: Target,
        #[arg(long)]
        delete_children: bool,
    },
}
#[derive(Subcommand)]
enum Groups {
    List,
    Add {
        name: String,
    },
    Update {
        #[command(flatten)]
        target: Target,
        name: String,
    },
    Move {
        #[command(flatten)]
        target: Target,
        #[arg(long)]
        before: Option<Uuid>,
    },
    Delete(Target),
}
#[derive(Subcommand)]
enum Tags {
    List,
    Add { name: String },
    Rename { old: String, new: String },
    Delete { name: String },
}

fn parse<T: DeserializeOwned>(s: Option<String>) -> Result<Option<T>> {
    serde_json::from_value(json!(s)).map_err(|e| Error::Invalid(e.to_string()))
}
fn run(db: &mut Database, cmd: Cmd) -> Result<Value> {
    use Task::*;
    match cmd {
        Cmd::Skill => unreachable!("skill is handled before opening storage"),
        Cmd::Todo(Get { id }) => Ok(json!(db.read()?.get(id)?)),
        Cmd::Todo(List {
            view,
            query,
            tag,
            status,
            priority,
            group_id,
            parent_id,
        }) => {
            let f = Filter {
                view,
                query,
                tag,
                status: parse(status)?,
                priority: parse(priority)?,
                group: group_id,
                parent: parent_id,
            };
            let now = chrono::Local::now();
            let state = db.read()?;
            let mut items = vec![];
            for t in state.todos() {
                if f.matches(t, &now)? {
                    items.push(t)
                }
            }
            Ok(json!(items))
        }
        Cmd::Todo(Add { title_text, fields }) => {
            let patch = fields.patch(title_text)?;
            db.write(|s| Ok(json!(s.save(None, patch, Placement::Keep, false)?)))
        }
        Cmd::Todo(Update {
            target,
            fields,
            confirm_open_children,
        }) => {
            let patch = fields.patch(None)?;
            db.write(|s| {
                Ok(json!(s.save(
                    target.key(),
                    patch,
                    Placement::Keep,
                    confirm_open_children
                )?))
            })
        }
        Cmd::Todo(Move {
            target,
            before,
            group_id,
            parent_id,
            ungroup,
            promote,
        }) => {
            let mut patch = json!({});
            if group_id.is_some() || ungroup {
                patch["groupId"] = json!(group_id)
            }
            if parent_id.is_some() || promote {
                patch["parentId"] = json!(parent_id)
            }
            db.write(|s| {
                Ok(json!(s.save(
                    target.key(),
                    patch,
                    before.map_or(Placement::End, Placement::Before),
                    false
                )?))
            })
        }
        Cmd::Todo(Delete {
            target,
            delete_children,
        }) => db.write(|s| {
            s.delete(target.id, target.revision, delete_children)?;
            Ok(json!({"deleted":target.id}))
        }),
        Cmd::Todo(task) => {
            let (target, status, confirm) = match task {
                Complete {
                    target,
                    confirm_open_children,
                } => (target, Status::Completed, confirm_open_children),
                Cancel {
                    target,
                    confirm_open_children,
                } => (target, Status::Cancelled, confirm_open_children),
                Reopen(target) => (target, Status::Open, false),
                _ => unreachable!(),
            };
            db.write(|s| {
                Ok(json!(s.save(
                    target.key(),
                    json!({"status":status}),
                    Placement::Keep,
                    confirm
                )?))
            })
        }
        Cmd::Group(Groups::List) => Ok(json!(db.read()?.groups())),
        Cmd::Group(op) => db.write(|s| {
            Ok(match op {
                Groups::Add { name } => json!(s.group(None, Some(&name), None)?),
                Groups::Move { target, before } => json!(s.group(target.key(), None, before)?),
                Groups::Update { target, name } => {
                    json!(s.group(target.key(), Some(&name), None)?)
                }
                Groups::Delete(t) => {
                    s.delete_group(t.id, t.revision)?;
                    json!({"deleted":t.id})
                }
                Groups::List => unreachable!(),
            })
        }),
        Cmd::Tag(Tags::List) => Ok(json!(db.read()?.tags())),
        Cmd::Tag(op) => db.write(|s| {
            match op {
                Tags::Add { name } => s.tag(None, Some(&name))?,
                Tags::Rename { old, new } => s.tag(Some(&old), Some(&new))?,
                Tags::Delete { name } => s.tag(Some(&name), None)?,
                Tags::List => unreachable!(),
            }
            Ok(json!(s.tags()))
        }),
    }
}
fn fail(e: Error) -> ! {
    let (exit, code) = match e {
        Error::Invalid(_) => (2, "INVALID_INPUT"),
        Error::Missing => (3, "NOT_FOUND"),
        Error::Conflict => (4, "CONFLICT"),
        _ => (5, "STORAGE_ERROR"),
    };
    eprintln!("{}", json!({"code":code,"message":e.to_string()}));
    std::process::exit(exit)
}
fn main() {
    let cli = Cli::try_parse().unwrap_or_else(|e| {
        if e.use_stderr() {
            fail(Error::Invalid(e.to_string()))
        } else {
            e.exit()
        }
    });
    if matches!(cli.cmd, Cmd::Skill) {
        print!("{}", include_str!("../SKILL.md"));
        return;
    }
    let dir = cli
        .data_dir
        .map_or_else(data_dir, Ok)
        .unwrap_or_else(|e| fail(e));
    let mut db = Database::open(&dir)
        .unwrap_or_else(|e| fail(Error::Storage(format!("{}: {e}", dir.display()))));
    let result = run(&mut db, cli.cmd).unwrap_or_else(|e| fail(e));
    if cli.json {
        println!("{result}")
    } else {
        println!("{result:#}")
    }
}
