use chrono::DateTime;
use garona_core::*;
use serde_json::json;
#[test]
fn local_dates_and_instants() {
    let mut s = State::default();
    let now = DateTime::parse_from_rfc3339("2026-06-05T00:00:00+08:00").unwrap();
    let today = Filter {
        view: Some("today".into()),
        ..Default::default()
    };
    let overdue = Filter {
        view: Some("overdue".into()),
        ..Default::default()
    };
    for (plan, due, visible, late) in [
        (None, None, true, false),
        (None, Some("2026-06-06"), true, false),
        (Some("2026-06-04"), None, true, false),
        (Some("2026-06-06"), None, false, false),
        (Some("2026-06-06"), Some("2026-06-05"), true, false),
        (None, Some("2026-06-04"), true, true),
        (None, Some("2026-06-04T16:00:00Z"), true, false),
        (None, Some("2026-06-04T15:59:59Z"), true, true),
        (Some("2026-06-05T16:00:00Z"), None, false, false),
    ] {
        let t = s
            .save(
                None,
                json!({"title":"a","scheduled":plan,"due":due}),
                Placement::Keep,
                false,
            )
            .unwrap();
        assert_eq!(today.matches(&t, &now).unwrap(), visible);
        assert_eq!(overdue.matches(&t, &now).unwrap(), late);
    }
}
#[test]
fn dense_insertion() {
    let mut s = State::default();
    let first = s
        .save(None, json!({"title":"first"}), Placement::Keep, false)
        .unwrap();
    let mut right = s
        .save(None, json!({"title":"last"}), Placement::End, false)
        .unwrap();
    for _ in 0..80 {
        let t = s
            .save(
                None,
                json!({"title":"new"}),
                Placement::Before(right.id),
                false,
            )
            .unwrap();
        assert!(first.sort_order < t.sort_order && t.sort_order < right.sort_order);
        right = t;
    }
}

#[test]
fn failed_batch_rolls_back() {
    let root = tempfile::tempdir().unwrap();
    let mut db = Database::open(root.path()).unwrap();
    let result = db.write(|s| {
        s.group(None, Some("测试"), None)?;
        s.save(
            None,
            json!({"title":"item","tags":["a"]}),
            Placement::Keep,
            false,
        )?;
        s.save(None, json!({"title":""}), Placement::Keep, false)
    });
    assert!(matches!(result, Err(Error::Invalid(_))));
    let s = db.read().unwrap();
    assert!(s.groups().is_empty() && s.todos().is_empty() && s.tags().is_empty());
}
