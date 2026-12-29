use super::*;
fn sample() -> Feed {
    serde_json::from_str(include_str!("sample.json")).unwrap()
}
fn with_selection() -> Panel {
    let mut panel = Panel::default();
    panel.apply(sample());
    panel.open = true;
    panel.select(0);
    panel
}
#[test]
fn count_and_archive_are_independent_of_todos() {
    let mut p = with_selection();
    assert_eq!(p.count(), 4);
    assert_eq!(p.items().len(), 5);
    assert_eq!(
        p.selected().unwrap().url(),
        "https://github.com/plait-board/drawnix/pull/449"
    );
    p.back();
    assert!(p.open);
    p.toggle_archive();
    assert_eq!(p.items().len(), 2);
    p.select(0);
    p.toggle_mark(true);
    assert!(p.local.marks.is_empty());
    assert_eq!(p.count(), 4);
    p.close();
    assert!(!p.archive && !p.open && p.selected().is_none());
}
#[test]
fn action_opens_the_relevant_github_view_and_keeps_the_original_link() {
    let f = sample();
    let e = &f.items[1];
    assert_eq!(e.action_label(), "看改动 ↗");
    assert!(e.body().contains("Vite"));
    assert!(e.tip().contains("package.json"));
    assert!(e.tip().contains(&e.title));
    assert_eq!(e.link(Link::Original).unwrap(), e.url());
    assert_eq!(e.link(Link::Action).unwrap(), format!("{}/files", e.url()));
    assert_eq!(
        e.link(Link::Related).unwrap(),
        "https://github.com/11suixing11/mindnotes-pro/pull/202/files"
    );
    let old = &f.items[2];
    assert_eq!(old.link(Link::Action).unwrap(), old.url());
    assert!(old.link(Link::Related).is_none());
    for compact in [true, false] {
        let layout = crate::draw::Layout::new(compact);
        assert!(layout.related_hit(262, layout.start + 10));
        assert!(!layout.related_hit(35, layout.start + 10));
        assert!(!layout.related_hit(262, layout.start + 25));
    }
}
#[test]
fn review_anchors_only_point_to_the_current_pull_request() {
    let mut f = sample();
    let e = &mut f.items[0];
    for (anchor, suffix) in [
        (Anchor::Inline(999), "#discussion_r999"),
        (Anchor::Comment(55), "#issuecomment-55"),
        (Anchor::Review(20), "#pullrequestreview-20"),
    ] {
        let guide = e.guide.as_mut().unwrap();
        guide.target = Target::Conversation;
        guide.anchor = Some(anchor);
        assert_eq!(
            e.link(Link::Action).unwrap(),
            format!("{}{suffix}", e.url())
        );
    }
}
#[test]
fn checks_links_are_constrained_and_cannot_redirect_to_another_host() {
    let mut f = sample();
    let e = &mut f.items[1];
    e.guide.as_mut().unwrap().target = Target::Checks;
    assert_eq!(e.link(Link::Action).unwrap(), format!("{}/checks", e.url()));
    e.guide.as_mut().unwrap().related = Some(e.number);
    assert!(!e.valid());
    let bad = include_str!("sample.json").replace("\"files\"", "\"https://example.com\"");
    assert!(serde_json::from_str::<Feed>(&bad).is_err());
}
#[test]
fn handled_events_stay_quiet_until_relevant_change() {
    let mut p = with_selection();
    p.toggle_mark(false);
    assert_eq!(p.count(), 3);
    assert_eq!(p.selected().unwrap().id, "demo0");
    assert_ne!(p.items()[0].id, "demo0");
    assert!(p.acknowledged(p.selected().unwrap()));
    p.apply(sample());
    assert_eq!(p.count(), 3);
    assert_eq!(p.selected().unwrap().id, "demo0");
    let mut f = sample();
    f.items[0].event = "next-review".into();
    p.apply(f);
    assert_eq!(p.count(), 4);
    assert!(p.local.marks.is_empty());
}
#[test]
fn merged_or_waiting_cancels_timer_without_retargeting_rows() {
    for kind in [Kind::Waiting, Kind::Merged, Kind::Closed] {
        let mut p = with_selection();
        p.toggle_mark(true);
        let mut f = sample();
        f.items[0].kind = kind;
        f.items[0].event.clear();
        p.apply(f);
        assert!(p.due(i64::MAX).is_empty());
        assert_eq!(p.count(), 3);
        if kind == Kind::Waiting {
            assert_eq!(p.selected().unwrap().id, "demo0")
        } else {
            assert!(p.selected().is_none())
        }
    }
}
#[test]
fn mark_survives_restart_without_copying_contents() {
    let dir = std::env::temp_dir().join(format!("dfacm-gh-test-{}", std::process::id()));
    let tasks = dir.join("tasks.json");
    let file = dir.join("github-local.json");
    assert!(!file.exists());
    let mut p = Panel::new(Some(&tasks));
    p.apply(sample());
    p.select(0);
    p.toggle_mark(true);
    let at = p.alarm(p.selected().unwrap()).unwrap();
    assert!((1799..=1800).contains(&(at - clock::now())));
    assert!(!tasks.exists());
    let raw = fs::read_to_string(&file).unwrap();
    for word in ["isMainPointer", "drawnix", "画布", "author", "token"] {
        assert!(!raw.contains(word));
    }
    let mut p = Panel::new(Some(&tasks));
    p.apply(sample());
    assert!(p.due(at - 1).is_empty());
    assert_eq!(p.due(at), ["demo0"]);
    p.select(0);
    p.toggle_mark(true);
    assert!(p.due(at).is_empty());
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}
#[test]
fn wrong_account_cannot_reuse_marks_or_summaries() {
    let mut p = with_selection();
    p.toggle_mark(false);
    p.active[0].summary = Some("old".into());
    let mut f = sample();
    f.viewer = "next".into();
    p.apply(f);
    assert!(p.selected().is_none());
    assert_eq!(p.count(), 4);
    assert!(p.active.iter().all(|e| e.summary.is_none()));
}
#[test]
fn partial_results_keep_unseen_timers_without_firing() {
    let mut p = with_selection();
    p.toggle_mark(true);
    let mut f = sample();
    f.partial = true;
    f.items.remove(0);
    p.apply(f);
    assert!(p.due(i64::MAX).is_empty());
    p.apply(sample());
    assert_eq!(p.due(i64::MAX).len(), 1);
}
#[test]
fn offline_keeps_snapshot_and_stale_summary_is_ignored() {
    let mut p = with_selection();
    let (tx, rx) = mpsc::channel();
    tx.send(Err("offline")).unwrap();
    p.worker = Some(rx);
    assert!(p.poll(2));
    assert!(p.stale);
    assert_eq!(p.count(), 4);
    p.apply(sample());
    let (tx, rx) = mpsc::channel();
    tx.send(Ok(Update::Summary(
        "demo0".into(),
        Summary {
            viewer: "preview".into(),
            head: "old".into(),
            updated: "old".into(),
            text: "ignored".into(),
        },
    )))
    .unwrap();
    p.worker = Some(rx);
    assert!(p.poll(2));
    assert!(p.selected().unwrap().summary.is_none());
}
#[test]
fn reject_invalid_links_and_duplicate_ids() {
    let mut f = sample();
    assert!(f.valid());
    for name in [
        "../demo",
        "foo/..",
        "host/item?redirect=1",
        "a/b#x",
        "a/b/c",
        "/x",
    ] {
        f.items[0].repo = name.into();
        assert!(!f.valid())
    }
    let mut f = sample();
    f.items[0].id = f.items[1].id.clone();
    assert!(!f.valid());
}
#[test]
#[ignore = "reads GitHub using the installed Patchlyra, prints totals only"]
fn live_bridge() {
    let Update::Feed(f) = bridge::run(Job::Sync).expect("Live bridge unavailable") else {
        panic!()
    };
    assert!(f.valid());
    let mut p = Panel::default();
    p.apply(f);
    println!(
        "Github sync: {} actionable / {} open / {} archived",
        p.count(),
        p.active.len(),
        p.recent.len()
    );
}

fn decisions() -> Feed {
    serde_json::from_str(include_str!("demo.json")).unwrap()
}

#[test]
fn group_is_one_row_and_marks_apply_to_one_event() {
    assert!(decisions().valid());
    let mut p = Panel::demo();
    assert_eq!(p.count(), 2);
    assert_eq!(p.open_count(), 6);
    assert_eq!(p.items().len(), 3);
    assert!(p.row_info(p.items()[0]).contains("#495 · #496 · #497"));
    p.select(0);
    assert_eq!(p.position(), Some((1, 3)));
    p.switch(false);
    assert_eq!(p.position(), Some((3, 3)));
    p.toggle_mark(true);
    assert_eq!(p.due(i64::MAX), ["demo497:confirm"]);
    p.switch(true);
    assert_eq!(p.selected().unwrap().number, 495);
    assert!(p.alarm(p.selected().unwrap()).is_none());
    p.toggle_mark(false);
    assert_eq!(p.count(), 2);
    assert!(p.row_info(p.items()[0]).contains("余 2/3"));
    p.switch(true);
    assert!(!p.acknowledged(p.selected().unwrap()));
    p.toggle_mark(false);
    p.switch(true);
    p.toggle_mark(false);
    assert!(p.due(i64::MAX).is_empty());
    assert_eq!(p.count(), 1);
    assert_eq!(p.selected().unwrap().number, 497);
    p.apply(decisions());
    assert_eq!(p.count(), 1);
    p.toggle_mark(false);
    assert_eq!(p.count(), 2);
}

#[test]
fn waiting_for_upstream_has_no_alarm_and_links_to_the_fix() {
    let mut p = Panel::demo();
    p.select(2);
    let e = p.selected().unwrap();
    assert_eq!(e.kind, Kind::Upstream);
    assert_eq!(e.label(), "等上游");
    assert!(!e.actionable());
    assert_eq!(
        e.link(Link::Related).unwrap(),
        "https://github.com/plait-board/drawnix/pull/489"
    );
    assert_eq!(
        e.link(Link::Action).unwrap(),
        "https://github.com/plait-board/drawnix/pull/495/checks"
    );
    p.toggle_mark(true);
    assert!(p.local.marks.is_empty());
    p.toggle_archive();
    assert_eq!(p.items().len(), 1);
    assert_eq!(p.count(), 2);
    assert!(p.position().is_none());
}

#[test]
fn resolving_one_task_does_not_select_a_sibling_or_a_different_task_of_that_pr() {
    let mut p = Panel::demo();
    p.select(0);
    p.switch(true);
    p.toggle_mark(true);
    let mut f = decisions();
    f.items
        .retain(|e| e.number != 496 || e.kind != Kind::Confirm);
    p.apply(f);
    assert!(p.selected().is_none());
    assert!(p.due(i64::MAX).is_empty());
    assert_eq!(p.open_count(), 6);
    assert_eq!(p.count(), 2);
    p.select(0);
    assert_eq!(p.position(), Some((1, 2)));
    let mut f = decisions();
    f.items.retain(|e| e.kind != Kind::Confirm);
    p.apply(f);
    assert_eq!(p.count(), 1);
    assert_eq!(p.items()[0].kind, Kind::Obsolete);
    assert_eq!(p.items()[1].kind, Kind::Upstream);
    assert_eq!(p.open_count(), 6);
}

#[test]
fn group_is_scoped_to_repo_and_kind_and_rejects_malformed_entries() {
    let mut f = decisions();
    f.items[0].repo = "other/board".into();
    f.items[1].kind = Kind::Ci;
    let mut p = Panel::default();
    p.apply(f);
    assert_eq!(p.count(), 4);
    let mut f = decisions();
    f.items[0].group = Some("not-a-group".into());
    assert!(!f.valid());
    let mut f = decisions();
    let i = f
        .items
        .iter_mut()
        .find(|e| e.kind == Kind::Upstream)
        .unwrap();
    i.guide.as_mut().unwrap().related = None;
    assert!(!f.valid());
    for small in [true, false] {
        let l = crate::draw::Layout::new(small);
        assert_eq!(l.member_hit(225, l.start - 15), Some(false));
        assert_eq!(l.member_hit(282, l.start - 15), Some(true));
        assert_eq!(l.member_hit(282, l.start + 5), None);
    }
}
