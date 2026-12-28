//! Read-only adapter for Windows' built-in SQLite. No command-line helper or bundled DLL.
use std::{
    ffi::{CStr, CString, c_char, c_void},
    path::Path,
    ptr::{null, null_mut},
};
type Handle = *mut c_void;
use std::sync::OnceLock;
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
struct Api {
    open: unsafe extern "C" fn(*const c_char, *mut Handle, i32, *const c_char) -> i32,
    close: unsafe extern "C" fn(Handle) -> i32,
    prepare:
        unsafe extern "C" fn(Handle, *const c_char, i32, *mut Handle, *mut *const c_char) -> i32,
    bind: unsafe extern "C" fn(
        Handle,
        i32,
        *const c_char,
        i32,
        Option<unsafe extern "C" fn(Handle)>,
    ) -> i32,
    step: unsafe extern "C" fn(Handle) -> i32,
    text: unsafe extern "C" fn(Handle, i32) -> *const c_char,
    finalize: unsafe extern "C" fn(Handle) -> i32,
}
// Load once, only on the first visit to the panel. Keep the module alive for the process.
fn load() -> Option<Api> {
    unsafe {
        let lib = LoadLibraryExW(
            crate::wide("winsqlite3.dll").as_ptr(),
            null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if lib.is_null() {
            return None;
        }
        macro_rules! symbol {
            ($name:literal) => {{
                let proc = GetProcAddress(lib, $name.as_ptr().cast())?;
                #[allow(clippy::missing_transmute_annotations)]
                std::mem::transmute(proc)
            }};
        }
        Some(Api {
            open: symbol!(c"sqlite3_open_v2"),
            close: symbol!(c"sqlite3_close"),
            prepare: symbol!(c"sqlite3_prepare_v2"),
            bind: symbol!(c"sqlite3_bind_text"),
            step: symbol!(c"sqlite3_step"),
            text: symbol!(c"sqlite3_column_text"),
            finalize: symbol!(c"sqlite3_finalize"),
        })
    }
}
const READ_ONLY: i32 = 1;
const ROW: i32 = 100;
const DONE: i32 = 101;
pub struct Db(Handle, &'static Api);
struct Statement(Handle, &'static Api);
impl Drop for Db {
    fn drop(&mut self) {
        unsafe {
            (self.1.close)(self.0);
        }
    }
}
impl Drop for Statement {
    fn drop(&mut self) {
        unsafe {
            (self.1.finalize)(self.0);
        }
    }
}
impl Db {
    pub fn open(path: &Path) -> Result<Self, ()> {
        let path = CString::new(path.to_str().ok_or(())?).map_err(|_| ())?;
        static API: OnceLock<Option<Api>> = OnceLock::new();
        let api = API.get_or_init(load).as_ref().ok_or(())?;
        let mut db = Self(null_mut(), api);
        if unsafe { (api.open)(path.as_ptr(), &mut db.0, READ_ONLY, null()) } != 0 {
            return Err(());
        }
        Ok(db)
    }
    pub fn rows<const N: usize>(
        &self,
        sql: &CStr,
        id: Option<&str>,
    ) -> Result<Vec<[String; N]>, ()> {
        // The binding (SQLITE_STATIC) outlives the statement, including early returns.
        let key = id.map(CString::new).transpose().map_err(|_| ())?;
        let mut statement = Statement(null_mut(), self.1);
        let mut rows = Vec::new();
        unsafe {
            if (self.1.prepare)(self.0, sql.as_ptr(), -1, &mut statement.0, null_mut()) != 0
                || statement.0.is_null()
            {
                return Err(());
            }
            let stmt = statement.0;
            if let Some(id) = &key
                && (self.1.bind)(stmt, 1, id.as_ptr(), -1, None) != 0
            {
                return Err(());
            }
            loop {
                match (self.1.step)(stmt) {
                    ROW => rows.push(std::array::from_fn(|i| {
                        let s = (self.1.text)(stmt, i as i32);
                        if s.is_null() {
                            String::new()
                        } else {
                            CStr::from_ptr(s).to_string_lossy().into_owned()
                        }
                    })),
                    DONE => return Ok(rows),
                    _ => return Err(()),
                }
            }
        }
    }
}
