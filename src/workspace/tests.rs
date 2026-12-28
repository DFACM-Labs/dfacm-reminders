use super::*;

#[test]
#[ignore = "run with python tests/workspace_preview.py in an interactive desktop"]
fn desktop_scenario() {
    assert!(std::env::var_os("DFACM_WORKSPACE_TEST").is_some());
    crate::product::initialize(match std::env::var("DESKTOP_PRODUCT_TEST").as_deref() {
        Ok("reader") => crate::product::Product::Reader,
        Ok("codex") => crate::product::Product::Codex,
        _ => crate::product::Product::Dfacm,
    });
    crate::run(true, false, true);
}

#[test]
fn edit_follows_identity_and_keeps_notification() {
    let mut data = model::State::demo();
    data.tasks[1].schedule(Some(123));
    data.tasks[1].notified = true;
    let t = data.tasks[1].clone();
    data.toggle(0);
    let original = Original {
        title: t.title,
        remind_at: t.remind_at,
    };
    save_task(
        &mut data,
        Some(t.id.clone()),
        "改标题",
        None,
        Some(original),
        clock::now(),
    )
    .unwrap();
    let edited = &data.tasks[task_index(&data, &t.id).unwrap()];
    assert_eq!(edited.title, "改标题");
    assert_eq!(edited.remind_at, Some(123));
    assert!(edited.notified);
}
#[test]
fn invalid_time_and_outdated_editor_do_not_overwrite() {
    let mut s = model::State::demo();
    let before = s.tasks.clone();
    let now = clock::now();
    let id = before[0].id.clone();
    assert!(
        save_task(
            &mut s,
            None,
            "无效",
            Some("2000-01-01T00:00".into()),
            None,
            now
        )
        .is_err()
    );
    assert!(
        save_task(
            &mut s,
            Some(id.clone()),
            "未保存",
            None,
            Some(Original {
                title: "旧版本".into(),
                remind_at: None
            }),
            now
        )
        .is_err()
    );
    assert_eq!(s.tasks, before);
    s.remove(Some(0));
    assert!(task_index(&s, &id).is_err());
}
#[test]
fn adding_and_cancelling_an_alarm_updates_the_same_widget_task() {
    let mut s = model::State::default();
    let base = clock::iso("2026-10-23T12:00:00Z").unwrap();
    save_task(
        &mut s,
        None,
        "  参加  周赛  ",
        Some("2026-10-25T18:20".into()),
        None,
        base,
    )
    .unwrap();
    let t = s.tasks[0].clone();
    assert_eq!(t.title, "参加 周赛");
    assert_eq!(
        clock::input_string(t.remind_at.unwrap()),
        "2026-10-25 18:20"
    );
    save_task(
        &mut s,
        Some(t.id),
        &t.title,
        Some(String::new()),
        Some(Original {
            title: t.title.clone(),
            remind_at: t.remind_at,
        }),
        base,
    )
    .unwrap();
    assert!(s.tasks[0].remind_at.is_none());
    assert_eq!(s.tasks.len(), 1);
}
#[test]
fn group_mark_is_local_and_does_not_switch_widget_selection() {
    let mut g = github::Panel::demo();
    g.open = true;
    g.select(0);
    let original = g.selected().unwrap().id.clone();
    let data = github_data(&g, true);
    let second = data["groups"][0]["items"][1]["id"].as_str().unwrap();
    g.mark_by_id(second, true);
    assert!(g.alarm(g.find(second).unwrap()).is_some());
    assert!(g.alarm(g.selected().unwrap()).is_none());
    g.mark_by_id(second, false);
    assert_eq!(original, g.selected().unwrap().id);
    assert!(g.acknowledged(g.find(second).unwrap()));
    assert!(!g.archive);
    assert!(g.groups(true).iter().all(|e| e.archived()));
}
#[test]
fn webview_does_not_accept_arbitrary_commands_or_urls() {
    for invalid in [
        r#"{"action":"site","site":"file:///C:/test"}"#,
        r#"{"action":"shell"}"#,
        r#"{"action":"openPr","link":"javascript:1","id":"x"}"#,
    ] {
        assert!(serde_json::from_str::<Command>(invalid).is_err());
    }
}
