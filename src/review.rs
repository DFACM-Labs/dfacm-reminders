//! Read-only incremental review and an explicit, local checkpoint action.
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
};

#[derive(Default)]
pub struct Panel {
    pub id: String,
    pub report: Option<Value>,
    pub error: Option<&'static str>,
    pub marked: bool,
    worker: Option<Receiver<Result<Value, &'static str>>>,
}

impl Panel {
    pub fn loading(&self) -> bool {
        self.worker.is_some()
    }
    pub fn start(
        &mut self,
        id: String,
        url: String,
        root: Option<PathBuf>,
        mark: bool,
    ) -> Result<(), &'static str> {
        if self.loading() {
            return Err("正在读取复审信息");
        }
        let head = if mark {
            if id != self.id {
                return Err("请先读取这条 PR 的复审信息");
            }
            Some(
                self.report
                    .as_ref()
                    .and_then(|r| r["headSha"].as_str())
                    .ok_or("请先读取当前提交")?
                    .to_owned(),
            )
        } else {
            None
        };
        if !mark {
            self.report = None;
            self.marked = false;
        }
        self.id = id;
        self.error = None;
        let Some(root) = root else {
            if mark {
                self.marked = true;
            } else {
                self.report = Some(
                    json!({"url":url,"headSha":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","baselineSha":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","baselineSource":"my-review","checks":"SUCCESS","unresolved":1,
                    "changes":{"commits":1,"files":[{"path":"editor.py","additions":2,"deletions":1}]},
                    "threads":[{"author":"reviewer","path":"editor.py","text":"请核对空列表的处理","evidence":"lines_changed","resolved":false}],"reviews":[],"warnings":[]}),
                );
            }
            return Ok(());
        };
        let (tx, rx) = mpsc::channel();
        self.worker = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(crate::github::rereview(&url, &root, head.as_deref()));
        });
        Ok(())
    }
    pub fn poll(&mut self) -> bool {
        let Some(worker) = &self.worker else {
            return false;
        };
        let result = match worker.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return false,
            Err(_) => Err("复审读取中断，请重试"),
        };
        self.worker = None;
        match result {
            Ok(value) if value["marked"] == true => self.marked = true,
            Ok(value) => self.report = Some(value),
            Err(error) => self.error = Some(error),
        }
        true
    }
    pub fn snapshot(&self) -> Value {
        json!({"id":self.id,"report":self.report,"error":self.error,"loading":self.loading(),"marked":self.marked})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "read-only public PR replay through the packaged Python bridge"]
    fn public_bridge_replay() {
        assert!(std::env::var_os("DFACM_TEST_BRIDGE").is_some());
        let root = std::env::temp_dir().join(format!("pr-reader-public-{}", std::process::id()));
        assert!(!root.exists());
        let report = crate::github::rereview(
            "https://github.com/plait-board/drawnix/pull/449",
            &root,
            None,
        )
        .unwrap();
        assert_eq!(report["repository"], "plait-board/drawnix");
        assert_eq!(report["number"], 449);
        assert_eq!(report["marked"], false);
        assert!(
            !root.exists(),
            "read-only review must not create a checkpoint"
        );
    }
    #[test]
    fn checkpoint_requires_a_displayed_pr_and_does_not_follow_another_selection() {
        let mut panel = Panel::default();
        assert!(
            panel
                .start(
                    "first".into(),
                    "https://github.com/demo/editor/pull/1".into(),
                    None,
                    true
                )
                .is_err()
        );
        panel
            .start(
                "first".into(),
                "https://github.com/demo/editor/pull/1".into(),
                None,
                false,
            )
            .unwrap();
        assert!(
            panel
                .start(
                    "other".into(),
                    "https://github.com/demo/editor/pull/2".into(),
                    None,
                    true
                )
                .is_err()
        );
        panel
            .start(
                "first".into(),
                "https://github.com/demo/editor/pull/1".into(),
                None,
                true,
            )
            .unwrap();
        assert!(panel.marked);
        panel
            .start(
                "other".into(),
                "https://github.com/demo/editor/pull/2".into(),
                None,
                false,
            )
            .unwrap();
        assert!(!panel.marked);
        assert_eq!(
            panel.report.as_ref().unwrap()["url"],
            "https://github.com/demo/editor/pull/2"
        );
    }
}
