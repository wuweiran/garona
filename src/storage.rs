use super::*;
use rusqlite::{Connection, TransactionBehavior, params};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

pub struct Database(Connection);

pub fn data_dir() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().ok_or_else(|| invalid("缺少程序目录"))?;
    if dir.join("portable.flag").try_exists()? {
        return Ok(dir.join("data"));
    }
    std::env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("Garona"))
        .ok_or_else(|| invalid("请用 --data-dir 指定数据目录"))
}

fn rows<T: serde::de::DeserializeOwned>(db: &Connection, sql: &str) -> Result<Vec<T>> {
    let mut stmt = db.prepare(sql)?;
    stmt.query_map([], |row| row.get::<_, String>(0))?
        .map(|r| serde_json::from_str(&r?).map_err(|e| Error::Storage(e.to_string())))
        .collect()
}

fn load(db: &Connection) -> Result<State> {
    Ok(State {
        todos: rows(
            db,
            "SELECT body FROM todos ORDER BY json_extract(body,'$.sortOrder'),id",
        )?,
        groups: rows(
            db,
            "SELECT body FROM groups ORDER BY json_extract(body,'$.sortOrder'),id",
        )?,
        tags: db
            .prepare("SELECT name FROM tags")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?,
    })
}

// The write lock covers reading revisions, checking invariants and applying the delta.
fn sync<T: Serialize>(
    db: &Connection,
    table: &str,
    old: &[T],
    new: &[T],
    key: impl Fn(&T) -> (Uuid, u64),
) -> Result<()> {
    let mut previous: std::collections::HashMap<_, _> = old.iter().map(&key).collect();
    let mut put=db.prepare(&format!("INSERT INTO {table}(id,body) VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET body=excluded.body"))?;
    for row in new {
        let (id, rev) = key(row);
        if previous.remove(&id) != Some(rev) {
            let body = serde_json::to_string(row).map_err(|e| Error::Storage(e.to_string()))?;
            put.execute(params![id.to_string(), body])?;
        }
    }
    for id in previous.keys() {
        db.execute(
            &format!("DELETE FROM {table} WHERE id=?1"),
            [id.to_string()],
        )?;
    }
    Ok(())
}

impl Database {
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let mut db = Connection::open(dir.join("garona.db"))?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        match tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? {
            0 => tx.execute_batch(include_str!("schema.sql"))?,
            1 => (),
            _ => return Err(Error::Storage("数据库版本过高".into())),
        }
        tx.commit()?;
        Ok(Self(db))
    }
    pub fn data_version(&self) -> Result<i64> {
        Ok(self.0.query_row("PRAGMA data_version", [], |r| r.get(0))?)
    }
    pub fn read(&mut self) -> Result<State> {
        let tx = self.0.transaction()?;
        let state = load(&tx)?;
        tx.commit()?;
        Ok(state)
    }
    pub fn write<T>(&mut self, edit: impl FnOnce(&mut State) -> Result<T>) -> Result<T> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let old = load(&tx)?;
        let mut next = old.clone();
        let result = edit(&mut next)?;
        sync(&tx, "groups", &old.groups, &next.groups, |g| {
            (g.id, g.revision)
        })?;
        sync(&tx, "todos", &old.todos, &next.todos, |t| {
            (t.id, t.revision)
        })?;
        for removed in old.tags.difference(&next.tags) {
            tx.execute("DELETE FROM tags WHERE name=?1", [removed])?;
        }
        for added in next.tags.difference(&old.tags) {
            tx.execute("INSERT INTO tags(name) VALUES(?1)", [added])?;
        }
        tx.commit()?;
        Ok(result)
    }
}
