use super::*;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn list(title: &str) -> Vec<Task> {
    let mut s = State::default();
    s.add(title);
    s.tasks
}
fn binding(uid: u64, tasks: Vec<Task>) -> Binding {
    Binding {
        uid,
        device: "123abc".into(),
        local: vec![],
        protected: vec![],
        base: Snapshot { revision: 0, tasks },
    }
}
fn deliver(state: &mut State, update: Update) {
    let (tx, rx) = mpsc::channel();
    let mut sync = Sync {
        receiver: Some(rx),
        ..Default::default()
    };
    assert!(tx.send(Ok(update)).is_ok());
    assert!(sync.tick(state));
}
#[test]
fn legacy_ids_stable_and_local_import_explicit() {
    let mut s: State =
        serde_json::from_str(r#"{"version":1,"tasks":[{"title":"原有"},{"title":"原有"}]}"#)
            .unwrap();
    assert_ne!(s.tasks[0].id, s.tasks[1].id);
    let local = s.tasks.clone();
    s.bind(binding(7, list("云端")));
    assert_eq!(s.tasks.len(), 1);
    s.tasks[0].notified = true;
    s.import_local();
    s.import_local();
    assert!(s.tasks[0].notified);
    assert_eq!(s.tasks.len(), 3);
    let mut reopened: State = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    reopened.detach();
    assert_eq!(reopened.tasks, local);
    reopened.bind(binding(8, vec![]));
    assert!(reopened.tasks.is_empty());
    reopened.detach();
    reopened.bind(binding(7, s.account.unwrap().base.tasks));
    assert_eq!(reopened.tasks.len(), 3);
    assert!(reopened.unsent.is_empty());
}
#[test]
fn bidirectional_deletes_and_concurrent_edits() {
    let base = list("原题");
    let mut local = base.clone();
    local[0].title = "新题".into();
    let mut cloud = base.clone();
    cloud[0].done = true;
    let both = merge(&base, &local, &cloud);
    assert_eq!(both[0].title, "新题");
    assert!(both[0].done);
    assert!(merge(&base, &base, &[]).is_empty());
    assert!(merge(&base, &[], &base).is_empty());
    assert_eq!(merge(&base, &[], &cloud), cloud);
    assert_eq!(merge(&base, &local, &[]), local);
    cloud[0].title = "另一题".into();
    let split = merge(&base, &local, &cloud);
    assert_eq!(split.len(), 2);
    assert_ne!(split[0].id, split[1].id);
    assert_eq!(split[0].title, "新题");
    assert_eq!(split[1].title, "另一题");
}
#[test]
fn event_dedup_and_notification_receipts() {
    let mut local = list("比赛");
    local[0].event_key = Some("start:x".into());
    local[0].event_at = Some(80);
    local[0].schedule(Some(70));
    local[0].notified = true;
    let mut remote = shared(&local);
    assert!(!remote[0].notified);
    assert!(merge(&remote, &local, &remote)[0].notified);
    remote[0].schedule(Some(90));
    assert!(!merge(&shared(&local), &local, &remote)[0].notified);
    remote[0].id = device::id();
    assert_eq!(merge(&[], &local, &remote).len(), 1);
}
#[test]
fn edits_while_request_in_flight_are_not_lost() {
    let mut s = State::default();
    s.bind(binding(2, vec![]));
    s.add("上传中");
    let sent = s.tasks.clone();
    s.edit(0, "又改了");
    s.add("第二项");
    deliver(
        &mut s,
        Update::Synced(
            Snapshot {
                revision: 1,
                tasks: sent.clone(),
            },
            Some(sent),
        ),
    );
    assert_eq!(s.tasks.len(), 2);
    assert_eq!(s.tasks[0].title, "又改了");
    assert_eq!(s.account.unwrap().base.tasks[0].title, "上传中");
}
#[test]
fn invalid_data_and_account_mismatch_are_rejected() {
    assert!(
        reply(br#"{"ok":true,"uid":2,"revision":0,"tasks":[{"title":"x","done":false}]}"#).is_err()
    );
    let mut b = binding(2, vec![]);
    b.protected = device::protect("e".repeat(64).as_bytes(), true).unwrap();
    assert!(
        b.sync(vec![], |_, _| Ok(
            br#"{"ok":true,"uid":3,"revision":4,"tasks":[]}"#.to_vec()
        ))
        .is_err()
    );
    assert!(Binding::pair("bad", |_, _| panic!()).is_err());
}
#[test]
#[ignore = "requires Node.js and npm ci in server"]
fn desktop_server_round_trip() {
    let mut child = Command::new("node")
        .arg("server/tests/bridge.cjs")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut send = |message: serde_json::Value| {
        writeln!(input, "{message}").unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        let response: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(response["status"], 200);
        response["body"].clone()
    };
    let mut a = State::default();
    let mut b = State::default();
    for s in [&mut a, &mut b] {
        let result = send(json!({"key":9,"body":{"action":"code"}}));
        let grant = Binding::pair(result["code"].as_str().unwrap(), |code, body| {
            Ok(send(json!({"key":code,"body":body}))
                .to_string()
                .into_bytes())
        })
        .unwrap();
        assert!(
            !serde_json::to_string(&grant)
                .unwrap()
                .contains(&grant.secret().unwrap())
        );
        s.bind(grant);
    }
    // Register after pairing. Both devices should receive the same task on their next pull.
    let start = 4102444800_i64;
    let registration = json!({"key":9,"contest":{
        "domainId":"system", "docId":"abcdabcdabcdabcdabcdabcd",
        "title":"DFACM 周赛", "beginAt":start * 1000
    }});
    send(registration.clone());
    send(registration);
    let mut sync = |s: &mut State| {
        let update = s
            .account
            .as_ref()
            .unwrap()
            .sync(shared(&s.tasks), |key, body| {
                Ok(send(json!({"key":key,"body":body}))
                    .to_string()
                    .into_bytes())
            })
            .unwrap();
        deliver(s, update);
    };
    sync(&mut a);
    sync(&mut b);
    assert_eq!(a.tasks.len(), 1);
    assert_eq!(a.tasks, b.tasks);
    let contest = &a.tasks[0];
    assert_eq!(contest.title, "参加比赛：DFACM 周赛");
    assert_eq!(contest.event_at, Some(start));
    assert_eq!(contest.remind_at, Some(start - 900));
    assert!(!contest.due(start - 901) && contest.due(start - 900));
    b.toggle(0);
    sync(&mut b);
    sync(&mut a);
    assert!(a.tasks[0].done && !a.tasks[0].due(start));
    a.remove(Some(0));
    sync(&mut a);
    sync(&mut b);
    assert!(b.tasks.is_empty());

    a.add("第一台电脑");
    a.tasks[0].schedule(Some(1893488400));
    a.tasks[0].notified = true;
    sync(&mut a);
    b.add("第二台离线新增");
    sync(&mut b);
    sync(&mut b);
    sync(&mut a);
    assert_eq!(a.tasks.len(), 2);
    assert!(a.tasks[0].notified && !b.tasks[0].notified);
    b.toggle(0);
    sync(&mut b);
    sync(&mut a);
    assert!(a.tasks[1].done);
    a.remove(Some(1));
    sync(&mut a);
    sync(&mut b);
    assert_eq!(b.tasks.len(), 1);
    let web = send(json!({"key":9,"body":{"action":"sync","revision":-1}}));
    assert_eq!(web["tasks"][0]["title"], "第二台离线新增");
    drop(input);
    assert!(child.wait().unwrap().success());
}
