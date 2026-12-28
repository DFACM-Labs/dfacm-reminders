//! One user-visible Windows login item. Keep its last registered command separate
//! from tasks.json so restoring a task backup cannot undo the user's opt-out.
use crate::wide;
use std::{env, io, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS},
    System::Registry::*,
};

#[cfg(test)]
const NAME: &str = "DFACM Reminders";
const LAST: &str = "LastStartupCommand";
fn user_keys() -> Keys<'static> {
    Keys {
        run: r"Software\Microsoft\Windows\CurrentVersion\Run",
        preferences: crate::product::current().preferences_key(),
        name: crate::product::current().startup_name(),
    }
}
struct Keys<'a> {
    run: &'a str,
    preferences: &'a str,
    name: &'a str,
}

fn read(key: &str, name: &str) -> io::Result<Option<Vec<u16>>> {
    let mut value = [0u16; 512];
    let mut bytes = size_of_val(&value) as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            value.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    match code {
        ERROR_SUCCESS => Ok(Some(value[..bytes as usize / 2].to_vec())),
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
        e => Err(io::Error::from_raw_os_error(e as i32)),
    }
}
fn write(key: &str, name: &str, value: &[u16]) -> io::Result<()> {
    let code = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            REG_SZ,
            value.as_ptr().cast(),
            size_of_val(value) as u32,
        )
    };
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}
fn command(path: &Path) -> io::Result<Vec<u16>> {
    // Run receives a Windows command line. Preserve spaces and Unicode verbatim.
    let mut value = vec![b'"' as u16];
    value.extend(path.as_os_str().encode_wide());
    value.extend([b'"' as u16, 0]);
    if value.len() > 260 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "程序路径太长，请移至较短的本地路径后重试",
        ));
    }
    Ok(value)
}
impl Keys<'_> {
    fn apply(&self, exe: &Path, requested: Option<bool>) -> io::Result<bool> {
        let registered = read(self.run, self.name)?;
        let last = read(self.preferences, LAST)?;
        // A missing item after a previous registration is a deliberate opt-out.
        if registered.is_none()
            && (requested == Some(false) || (requested.is_none() && last.is_some()))
        {
            return Ok(false);
        }
        let desired = command(exe)?;
        if registered
            .as_ref()
            .is_some_and(|v| *v != desired && Some(v) != last.as_ref())
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "同名启动项由其他程序管理，未修改",
            ));
        }
        if requested == Some(false) {
            if last.is_none() {
                write(self.preferences, LAST, &desired)?;
            }
            let code = unsafe {
                RegDeleteKeyValueW(
                    HKEY_CURRENT_USER,
                    wide(self.run).as_ptr(),
                    wide(self.name).as_ptr(),
                )
            };
            if !matches!(code, ERROR_SUCCESS | ERROR_FILE_NOT_FOUND) {
                return Err(io::Error::from_raw_os_error(code as i32));
            }
            return Ok(false);
        }
        if registered.as_ref() != Some(&desired) {
            write(self.run, self.name, &desired)?;
        }
        if last.as_ref() != Some(&desired) {
            write(self.preferences, LAST, &desired)?;
        }
        Ok(true)
    }
}

pub fn available() -> bool {
    !cfg!(debug_assertions)
        && !crate::has_arg("--demo")
        && !crate::has_arg("--preview")
        && env::var_os(crate::product::current().data_env()).is_none_or(|s| s.is_empty())
}
pub fn enabled() -> io::Result<bool> {
    let keys = user_keys();
    Ok(read(keys.run, keys.name)?.as_ref() == Some(&command(&env::current_exe()?)?))
}
pub fn configure(requested: Option<bool>) -> io::Result<bool> {
    user_keys().apply(&env::current_exe()?, requested)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoted_command_for_localized_paths() {
        let exe = Path::new(r"C:\待办 工具\DFACM Reminders.exe");
        assert_eq!(
            command(exe).unwrap(),
            wide(r#""C:\待办 工具\DFACM Reminders.exe""#)
        );
        assert!(command(Path::new(&"a".repeat(260))).is_err());
    }
    #[test]
    fn isolated_login_item_lifecycle() {
        // Use a disposable application key, never the Windows Run key.
        let subkey = format!(
            r"Software\DFACM-Reminders-test-{}-{}",
            std::process::id(),
            crate::clock::now()
        );
        let keys = Keys {
            run: &subkey,
            preferences: &subkey,
            name: NAME,
        };
        let exe = Path::new(r"C:\测试 路径\DFACM-Reminders-x64.exe");
        let moved = Path::new(r"D:\工具\DFACM-Reminders-x64.exe");
        assert!(keys.apply(exe, None).unwrap());
        assert!(keys.apply(exe, None).unwrap());
        assert_eq!(read(keys.run, NAME).unwrap(), Some(command(exe).unwrap()));
        assert!(keys.apply(moved, None).unwrap());
        assert_eq!(read(keys.run, NAME).unwrap(), Some(command(moved).unwrap()));
        assert!(!keys.apply(moved, Some(false)).unwrap());
        assert!(!keys.apply(exe, None).unwrap());
        assert!(read(keys.run, NAME).unwrap().is_none());
        assert!(keys.apply(exe, Some(true)).unwrap());
        write(keys.run, NAME, &wide("unrelated")).unwrap();
        assert!(keys.apply(exe, None).is_err());
        assert!(keys.apply(exe, Some(false)).is_err());
        assert_eq!(read(keys.run, NAME).unwrap(), Some(wide("unrelated")));
        assert_eq!(
            unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(&subkey).as_ptr()) },
            ERROR_SUCCESS
        );
    }
}
