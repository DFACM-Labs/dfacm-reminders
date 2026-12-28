//! Only the installed, adjacent PR Reader zipapp can supply GitHub data.
use super::{Feed, Summary};
use serde::Deserialize;
use std::{
    env, fs,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Deserialize)]
struct Runtime {
    python: PathBuf,
    gh: PathBuf,
    codex: Option<PathBuf>,
}

pub enum Job {
    Sync,
    Explain { id: String, url: String },
}

pub enum Update {
    Feed(Feed),
    Summary(String, Summary),
}

fn directory() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(path) = env::var_os("DFACM_TEST_BRIDGE") {
        return Some(path.into());
    }
    env::current_exe().ok()?.parent().map(PathBuf::from)
}

pub fn installed() -> bool {
    directory().is_some_and(|p| {
        p.join("pr-reader.pyz").is_file() && p.join("pr-reader.runtime.json").is_file()
    })
}

pub fn run(job: Job) -> Result<Update, &'static str> {
    let missing = "请安装 PR Reader 本机组件";
    let dir = directory().ok_or(missing)?;
    let runtime: Runtime =
        serde_json::from_slice(&fs::read(dir.join("pr-reader.runtime.json")).map_err(|_| missing)?)
            .map_err(|_| missing)?;
    if !runtime.python.is_absolute()
        || !runtime.gh.is_absolute()
        || !runtime.gh.is_file()
        || !runtime.python.is_file()
    {
        return Err("请检查 Python 和 GitHub CLI 安装");
    }
    let mut paths = vec![runtime.gh.parent().ok_or(missing)?.to_owned()];
    let mut cmd = Command::new(runtime.python);
    cmd.current_dir(&dir)
        .args(["-I", "-X", "utf8"])
        .arg(dir.join("pr-reader.pyz"))
        .arg("reminders")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    if let Job::Explain { url, .. } = &job {
        if let Some(codex) = runtime.codex.filter(|p| p.is_absolute() && p.is_file()) {
            paths.push(codex.parent().ok_or(missing)?.to_owned());
        }
        cmd.arg("--explain").arg(url);
    }
    paths.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
    cmd.env("PATH", env::join_paths(paths).map_err(|_| missing)?);
    let output = cmd.output().map_err(|_| missing)?;
    if !output.status.success() || output.stdout.len() > 2_000_000 {
        return Err(match job {
            Job::Sync => "读取失败，请检查网络和 gh 登录",
            Job::Explain { .. } => "提炼失败，请检查 Codex 登录或刷新",
        });
    }
    let invalid = "请更新 PR Reader 本机组件";
    match job {
        Job::Sync => {
            let feed: Feed = serde_json::from_slice(&output.stdout).map_err(|_| invalid)?;
            if !feed.valid() {
                return Err(invalid);
            }
            Ok(Update::Feed(feed))
        }
        Job::Explain { id, .. } => Ok(Update::Summary(
            id,
            serde_json::from_slice(&output.stdout).map_err(|_| invalid)?,
        )),
    }
}
