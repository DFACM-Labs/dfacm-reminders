//! Only the installed, adjacent Patchlyra zipapp can supply GitHub data.
use super::{Feed, Summary};
use serde::Deserialize;
use std::path::Path;
use std::{
    env, fs,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Runtime {
    python: Option<PathBuf>,
    gh: Option<PathBuf>,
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
    directory().is_some_and(|p| bundle(&p).is_some())
}

fn bundle(dir: &Path) -> Option<PathBuf> {
    ["patchlyra.pyz", "pr-reader.pyz"]
        .into_iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file())
}

fn runtime_path(dir: &Path) -> PathBuf {
    let canonical = dir.join("patchlyra.runtime.json");
    if canonical.is_file() {
        canonical
    } else {
        dir.join("pr-reader.runtime.json")
    }
}

fn tool(configured: Option<PathBuf>, name: &str) -> Option<PathBuf> {
    configured
        .filter(|p| p.is_absolute() && p.is_file())
        .or_else(|| {
            env::split_paths(&env::var_os("PATH")?)
                .map(|p| p.join(name))
                .find(|p| p.is_absolute() && p.is_file())
        })
}

fn command(ai: bool) -> Result<Command, &'static str> {
    let missing = "请安装 Patchlyra 本机组件";
    let dir = directory().ok_or(missing)?;
    let bundle = bundle(&dir).ok_or(missing)?;
    let runtime: Runtime = match fs::read(runtime_path(&dir)) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).map_err(|_| "请重新生成 Patchlyra 本机运行配置")?
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Runtime::default(),
        Err(_) => return Err(missing),
    };
    let python = tool(runtime.python, "python.exe")
        .ok_or("请安装 Python 3.11+ 并加入 PATH，或运行连接本机.ps1")?;
    let gh =
        tool(runtime.gh, "gh.exe").ok_or("请安装 GitHub CLI 并加入 PATH，或运行连接本机.ps1")?;
    let mut paths = vec![gh.parent().ok_or(missing)?.to_owned()];
    let mut cmd = Command::new(python);
    cmd.current_dir(&dir)
        .args(["-I", "-X", "utf8"])
        .arg(bundle)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    if ai && let Some(codex) = runtime.codex.filter(|p| p.is_absolute() && p.is_file()) {
        paths.push(codex.parent().ok_or(missing)?.to_owned());
    }
    paths.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
    cmd.env("PATH", env::join_paths(paths).map_err(|_| missing)?);
    Ok(cmd)
}

pub fn run(job: Job) -> Result<Update, &'static str> {
    let mut cmd = command(matches!(job, Job::Explain { .. }))?;
    cmd.arg("reminders");
    if let Job::Explain { url, .. } = &job {
        cmd.arg("--explain").arg(url);
    }
    let output = cmd
        .output()
        .map_err(|_| "Patchlyra 启动失败，请检查 Python 和 GitHub CLI")?;
    if !output.status.success() || output.stdout.len() > 2_000_000 {
        return Err(match job {
            Job::Sync => "读取失败，请检查网络和 gh 登录",
            Job::Explain { .. } => "提炼失败，请检查 Codex 登录或刷新",
        });
    }
    let invalid = "请更新 Patchlyra 本机组件";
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

pub(crate) fn rereview(
    url: &str,
    root: &Path,
    mark: Option<&str>,
) -> Result<serde_json::Value, &'static str> {
    let mut cmd = command(false)?;
    cmd.args(["rereview", url, "--format", "json", "--root"])
        .arg(root);
    if let Some(head) = mark {
        cmd.args(["--mark-reviewed", head]);
    }
    let output = cmd
        .output()
        .map_err(|_| "复审读取失败，请检查 Python 和 GitHub CLI")?;
    if !output.status.success() || output.stdout.len() > 2_000_000 {
        return Err("复审读取失败，请刷新 PR、检查 gh 登录后重试；阅读位置未确认更新");
    }
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|_| "请更新 Patchlyra 组件")?;
    let valid_head = report["headSha"]
        .as_str()
        .is_some_and(|s| s.len() == 40 && s.bytes().all(|c| c.is_ascii_hexdigit()));
    if report["schemaVersion"] != "1.0" || report["url"] != url || !valid_head {
        return Err("复审返回的 PR 信息不一致，请刷新后重试");
    }
    Ok(report)
}

#[cfg(test)]
mod branding_tests {
    use super::*;

    #[test]
    fn accepts_legacy_bundle_and_config_but_prefers_patchlyra() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!("patchlyra-bridge-{}-{unique}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        assert!(bundle(&dir).is_none());
        let legacy = dir.join("pr-reader.pyz");
        fs::write(&legacy, []).unwrap();
        fs::write(dir.join("pr-reader.runtime.json"), b"{}").unwrap();
        assert_eq!(bundle(&dir).unwrap(), legacy);
        assert_eq!(runtime_path(&dir), dir.join("pr-reader.runtime.json"));
        let canonical = dir.join("patchlyra.pyz");
        fs::write(&canonical, []).unwrap();
        assert_eq!(bundle(&dir).unwrap(), canonical);
        // Upgrading code alone must still use the user's original tool paths.
        assert_eq!(runtime_path(&dir), dir.join("pr-reader.runtime.json"));
        fs::write(dir.join("patchlyra.runtime.json"), b"{}").unwrap();
        assert_eq!(runtime_path(&dir), dir.join("patchlyra.runtime.json"));
        fs::remove_dir_all(dir).unwrap();
    }
}
