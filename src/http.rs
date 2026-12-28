//! HTTPS only, fixed DFACM host. Never forward credentials via redirects.
use crate::wide;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::Networking::WinHttp::*;
struct Internet(*mut c_void);
impl Internet {
    fn new(p: *mut c_void) -> Result<Self, String> {
        if p.is_null() {
            Err(failure())
        } else {
            Ok(Self(p))
        }
    }
}
impl Drop for Internet {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn failure() -> String {
    format!(
        "网络错误 {}",
        std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
    )
}
pub fn request(path: &str, post: Option<(&str, &[u8])>) -> Result<(u32, Vec<u8>), String> {
    let (method, headers, body) = match post {
        Some((headers, body)) => ("POST", wide(headers), body),
        None => ("GET", wide(""), &[][..]),
    };
    unsafe {
        let s = Internet::new(WinHttpOpen(
            wide(concat!(
                "DFACM-Reminders/",
                env!("CARGO_PKG_VERSION"),
                " (Windows)"
            ))
            .as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        if WinHttpSetTimeouts(s.0, 5000, 6000, 5000, 9000) == 0 {
            return Err(failure());
        }
        let conn = Internet::new(WinHttpConnect(s.0, wide("dfacm.xyz").as_ptr(), 443, 0))?;
        let r = Internet::new(WinHttpOpenRequest(
            conn.0,
            wide(method).as_ptr(),
            wide(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let opts =
            WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
        if WinHttpSetOption(
            r.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            (&opts as *const u32).cast(),
            4,
        ) == 0
            || WinHttpSendRequest(
                r.0,
                headers.as_ptr(),
                (headers.len() - 1) as u32,
                body.as_ptr().cast(),
                body.len() as u32,
                body.len() as u32,
                0,
            ) == 0
            || WinHttpReceiveResponse(r.0, null_mut()) == 0
        {
            return Err(failure());
        }
        let mut status = 0u32;
        let mut len = 4;
        if WinHttpQueryHeaders(
            r.0,
            WINHTTP_QUERY_FLAG_NUMBER | WINHTTP_QUERY_STATUS_CODE,
            null(),
            (&mut status as *mut u32).cast(),
            &mut len,
            null_mut(),
        ) == 0
        {
            return Err(failure());
        }
        if status != 200 {
            return Ok((status, Vec::new()));
        }
        let mut data = Vec::new();
        let mut buf = [0u8; 16384];
        let start = Instant::now();
        loop {
            let mut n = 0u32;
            if WinHttpReadData(r.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0 {
                return Err(failure());
            }
            if n == 0 {
                break;
            }
            if start.elapsed().as_secs() > 18 || data.len() + n as usize > 8 * 1024 * 1024 {
                return Err("服务响应超限".into());
            }
            data.extend_from_slice(&buf[..n as usize]);
        }
        Ok((status, data))
    }
}
