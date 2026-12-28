mod storage;
use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
pub use storage::*;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("记录不存在")]
    Missing,
    #[error("记录已修改，请重新读取")]
    Conflict,
    #[error("{0}")]
    Sql(#[from] rusqlite::Error),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("数据格式错误: {0}")]
    Storage(String),
}
pub type Result<T> = std::result::Result<T, Error>;
fn invalid(s: &str) -> Error {
    Error::Invalid(s.into())
}
fn name(s: &str) -> Result<String> {
    let s = s.trim();
    if s.is_empty() || s.contains(['\n', '\r']) {
        return Err(invalid("名称或标题必须是非空单行文本"));
    }
    Ok(s.into())
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Open,
    InProgress,
    Waiting,
    Completed,
    Cancelled,
}
impl Status {
    pub fn ended(self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    High,
    Medium,
    Low,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
#[serde(untagged)]
pub enum When {
    Date(NaiveDate),
    Instant(DateTime<Utc>),
}
impl When {
    fn date<T: TimeZone>(&self, now: &DateTime<T>) -> NaiveDate {
        match self {
            Self::Date(d) => *d,
            Self::Instant(t) => t.with_timezone(&now.timezone()).date_naive(),
        }
    }
    pub fn overdue<T: TimeZone>(&self, now: &DateTime<T>) -> bool {
        match self {
            Self::Date(d) => *d < now.date_naive(),
            Self::Instant(t) => t < now,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Todo {
    pub id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub status: Status,
    pub status_note: Option<String>,
    pub priority: Option<Priority>,
    pub group_id: Option<Uuid>,
    pub parent_id: Option<Uuid>,
    pub tags: BTreeSet<String>,
    pub sort_order: String,
    pub scheduled: Option<When>,
    pub due: Option<When>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub revision: u64,
}

#[derive(Default, Debug)]
pub struct Filter {
    pub view: Option<String>,
    pub query: Option<String>,
    pub group: Option<Uuid>,
    pub parent: Option<Uuid>,
    pub tag: Option<String>,
    pub status: Option<Status>,
    pub priority: Option<Priority>,
}
impl Filter {
    pub fn matches<T: TimeZone>(&self, t: &Todo, now: &DateTime<T>) -> Result<bool> {
        let today = now.date_naive();
        let plan = t.scheduled.as_ref().map(|d| d.date(now));
        let due = t.due.as_ref().map(|d| d.date(now));
        let active = !t.status.ended();
        let visible = match self.view.as_deref() {
            None => self.status.is_some() || active,
            Some("all") => active,
            Some("today") => {
                active && (plan.is_none_or(|d| d <= today) || due.is_some_and(|d| d <= today))
            }
            Some("upcoming") => {
                active && (plan.is_some_and(|d| d > today) || due.is_some_and(|d| d > today))
            }
            Some("overdue") => active && t.due.as_ref().is_some_and(|d| d.overdue(now)),
            Some("ungrouped") => active && t.group_id.is_none(),
            Some("waiting") => t.status == Status::Waiting,
            Some("completed") => t.status == Status::Completed,
            Some("cancelled") => t.status == Status::Cancelled,
            _ => return Err(invalid("未知视图")),
        };
        Ok(visible
            && self.group.is_none_or(|g| Some(g) == t.group_id)
            && self.parent.is_none_or(|p| Some(p) == t.parent_id)
            && self.tag.as_ref().is_none_or(|s| t.tags.contains(s))
            && self.status.is_none_or(|s| t.status == s)
            && self.priority.is_none_or(|p| t.priority == Some(p))
            && self.query.as_ref().is_none_or(|q| {
                [
                    Some(&t.title),
                    t.status_note.as_ref(),
                    t.description.as_ref(),
                ]
                .into_iter()
                .flatten()
                .any(|s| s.to_lowercase().contains(&q.to_lowercase()))
            }))
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: Uuid,
    pub name: String,
    pub sort_order: String,
    pub revision: u64,
}

#[derive(Default, Clone)]
pub struct State {
    todos: Vec<Todo>,
    groups: Vec<Group>,
    tags: BTreeSet<String>,
}

// Decimal keys never end in zero. Extend the common prefix until a digit fits.
fn between(left: &str, right: &str) -> String {
    let mut key = String::new();
    let mut bounded = true;
    for i in 0.. {
        let a = left.as_bytes().get(i).copied().unwrap_or(b'0');
        let b = if bounded {
            right.as_bytes().get(i).copied().unwrap_or(b'9')
        } else {
            b'9'
        };
        if b > a + 1 {
            key.push(((a + b) / 2) as char);
            break;
        }
        key.push(a as char);
        bounded &= a == b;
    }
    key
}
fn position(peers: impl Iterator<Item = (Uuid, String)>, before: Option<Uuid>) -> Result<String> {
    let mut left = String::new();
    for (id, key) in peers {
        if Some(id) == before {
            return Ok(between(&left, &key));
        }
        left = key;
    }
    if before.is_some() {
        return Err(invalid("目标位置必须是另一条同级记录"));
    }
    // Reserve space for repeated appends without growing a digit every few rows.
    let prefix = left.chars().take(16).collect::<String>();
    let base = format!("{prefix:0<16}").parse::<u64>().unwrap_or_default();
    if base < 9_999_999_999_999_990 {
        Ok(format!("{:016}5", base + 1))
    } else {
        Ok(between(&left, ""))
    }
}
fn check(actual: u64, expected: u64) -> Result<()> {
    if actual != expected {
        Err(Error::Conflict)
    } else {
        Ok(())
    }
}

pub enum Placement {
    Keep,
    End,
    Before(Uuid),
}

impl State {
    pub fn todos(&self) -> &[Todo] {
        &self.todos
    }
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }
    pub fn tags(&self) -> &BTreeSet<String> {
        &self.tags
    }
    pub fn get(&self, id: Uuid) -> Result<&Todo> {
        self.todos.iter().find(|t| t.id == id).ok_or(Error::Missing)
    }
    fn children(&self, id: Uuid) -> impl Iterator<Item = &Todo> {
        self.todos.iter().filter(move |t| t.parent_id == Some(id))
    }
    fn order(&self, t: &Todo, before: Option<Uuid>) -> Result<String> {
        position(
            self.todos
                .iter()
                .filter(|p| {
                    p.id != t.id
                        && p.parent_id == t.parent_id
                        && (t.parent_id.is_some() || p.group_id == t.group_id)
                })
                .map(|p| (p.id, p.sort_order.clone())),
            before,
        )
    }
    pub fn save(
        &mut self,
        target: Option<(Uuid, u64)>,
        patch: Value,
        placement: Placement,
        confirm: bool,
    ) -> Result<Todo> {
        let now = Utc::now();
        let mut t = if let Some((id, rev)) = target {
            let old = self.get(id)?;
            check(old.revision, rev)?;
            old.clone()
        } else {
            Todo {
                id: Uuid::now_v7(),
                title: String::new(),
                description: None,
                status: Status::Open,
                status_note: None,
                priority: None,
                group_id: None,
                parent_id: None,
                tags: BTreeSet::new(),
                sort_order: String::new(),
                scheduled: None,
                due: None,
                created_at: now,
                updated_at: now,
                completed_at: None,
                cancelled_at: None,
                revision: 0,
            }
        };
        let old = t.clone();
        let mut data = json!(t);
        for (k, v) in patch.as_object().ok_or_else(|| invalid("需要 JSON 对象"))? {
            match k.as_str() {
                "title" | "description" | "status" | "statusNote" | "priority" | "groupId"
                | "parentId" | "tags" | "scheduled" | "due" => data[k] = v.clone(),
                _ => return Err(invalid(&format!("不可写字段 {k}"))),
            }
        }
        t = serde_json::from_value(data).map_err(|e| invalid(&e.to_string()))?;
        t.title = name(&t.title)?;
        t.tags = t.tags.iter().map(|s| name(s)).collect::<Result<_>>()?;
        if let Some(pid) = t.parent_id {
            let p = self.get(pid)?;
            if pid == t.id || p.parent_id.is_some() || self.children(t.id).next().is_some() {
                return Err(invalid("仅支持一级子待办"));
            }
            if old.parent_id != Some(pid) && patch.get("groupId").is_none() {
                t.group_id = p.group_id
            }
        }
        if t.group_id
            .is_some_and(|g| !self.groups.iter().any(|p| p.id == g))
        {
            return Err(Error::Missing);
        }
        if t.status != old.status {
            if t.status.ended() && !confirm && self.children(t.id).any(|c| !c.status.ended()) {
                return Err(invalid("仍有未结束子项，请显式确认"));
            }
            t.completed_at = (t.status == Status::Completed).then_some(now);
            t.cancelled_at = (t.status == Status::Cancelled).then_some(now);
        }
        if target.is_none()
            || !matches!(placement, Placement::Keep)
            || old.parent_id != t.parent_id
            || old.group_id != t.group_id
        {
            t.sort_order = self.order(
                &t,
                match placement {
                    Placement::Before(id) => Some(id),
                    _ => None,
                },
            )?;
        }
        t.updated_at = now;
        t.revision += 1;
        self.tags.extend(t.tags.clone());
        self.todos.retain(|p| p.id != t.id);
        self.todos.push(t.clone());
        self.todos
            .sort_by(|a, b| (&a.sort_order, a.id).cmp(&(&b.sort_order, b.id)));
        Ok(t)
    }
    pub fn delete(&mut self, id: Uuid, rev: u64, cascade: bool) -> Result<()> {
        check(self.get(id)?.revision, rev)?;
        let children: Vec<_> = self.children(id).map(|c| (c.id, c.revision)).collect();
        for child in children {
            if cascade {
                self.todos.retain(|t| t.id != child.0)
            } else {
                self.save(
                    Some(child),
                    json!({"parentId":null}),
                    Placement::Keep,
                    false,
                )?;
            }
        }
        self.todos.retain(|t| t.id != id);
        Ok(())
    }
}

impl State {
    pub fn group(
        &mut self,
        target: Option<(Uuid, u64)>,
        label: Option<&str>,
        before: Option<Uuid>,
    ) -> Result<Group> {
        let mut g = if let Some((id, r)) = target {
            let g = self
                .groups
                .iter()
                .find(|g| g.id == id)
                .ok_or(Error::Missing)?;
            check(g.revision, r)?;
            g.clone()
        } else {
            Group {
                id: Uuid::now_v7(),
                name: String::new(),
                sort_order: String::new(),
                revision: 0,
            }
        };
        if let Some(s) = label {
            g.name = name(s)?;
            if self.groups.iter().any(|p| p.name == g.name && p.id != g.id) {
                return Err(invalid("分组已存在"));
            }
        }
        if g.name.is_empty() {
            return Err(invalid("缺少分组名"));
        }
        if label.is_none() || target.is_none() || before.is_some() {
            g.sort_order = position(
                self.groups
                    .iter()
                    .filter(|p| p.id != g.id)
                    .map(|p| (p.id, p.sort_order.clone())),
                before,
            )?;
        }
        g.revision += 1;
        self.groups.retain(|p| p.id != g.id);
        self.groups.push(g.clone());
        self.groups.sort_by(|a, b| a.sort_order.cmp(&b.sort_order));
        Ok(g)
    }
    pub fn delete_group(&mut self, id: Uuid, r: u64) -> Result<()> {
        check(
            self.groups
                .iter()
                .find(|g| g.id == id)
                .ok_or(Error::Missing)?
                .revision,
            r,
        )?;
        let affected: Vec<_> = self
            .todos
            .iter()
            .filter(|t| t.group_id == Some(id))
            .map(|t| (t.id, t.revision))
            .collect();
        for t in affected {
            self.save(Some(t), json!({"groupId":null}), Placement::Keep, false)?;
        }
        self.groups.retain(|g| g.id != id);
        Ok(())
    }
    pub fn tag(&mut self, old: Option<&str>, new: Option<&str>) -> Result<()> {
        let new = new.map(name).transpose()?;
        if new.as_ref().is_some_and(|s| self.tags.contains(s)) {
            return Err(invalid("标签已存在"));
        }
        if let Some(old) = old {
            if !self.tags.remove(old) {
                return Err(Error::Missing);
            }
            let now = Utc::now();
            for t in &mut self.todos {
                if t.tags.remove(old) {
                    t.tags.extend(new.clone());
                    t.updated_at = now;
                    t.revision += 1;
                }
            }
        }
        self.tags.extend(new);
        Ok(())
    }
}
