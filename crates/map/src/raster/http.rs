//! Synchronous WinHTTP transport. Called only by bounded worker threads.
use super::{Failure, MAX_FILE};
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows_sys::{Win32::Networking::WinHttp::*, core::w};

struct Handle(*mut c_void);
impl Handle {
    fn own(ptr: *mut c_void) -> Result<Self, Failure> {
        if ptr.is_null() {
            Err(Failure::Retry(0))
        } else {
            Ok(Self(ptr))
        }
    }
    fn option(&self, option: u32, value: u32) -> Result<(), Failure> {
        // SAFETY: these options each consume a DWORD synchronously.
        if unsafe { WinHttpSetOption(self.0, option, (&value as *const u32).cast(), 4) } == 0 {
            Err(Failure::Stop)
        } else {
            Ok(())
        }
    }
    fn number(&self, key: u32) -> Option<u32> {
        let mut value = 0u32;
        let mut length = 4;
        // SAFETY: the numeric query writes one DWORD into a live buffer.
        let ok = unsafe {
            WinHttpQueryHeaders(
                self.0,
                key | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&mut value as *mut u32).cast(),
                &mut length,
                null_mut(),
            )
        };
        (ok != 0).then_some(value)
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: each non-null handle has exactly one owner on this thread.
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub(super) fn get(url: &str, stop: &AtomicBool) -> Result<Vec<u8>, Failure> {
    let started = Instant::now();
    let text = wide(url);
    let mut parts = URL_COMPONENTS {
        dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
        dwHostNameLength: u32::MAX,
        dwUrlPathLength: u32::MAX,
        dwExtraInfoLength: u32::MAX,
        ..Default::default()
    };
    // SAFETY: WinHTTP borrows the terminated input while we copy each parsed
    // component. All handles and their parent sessions live through the read.
    unsafe {
        if WinHttpCrackUrl(text.as_ptr(), 0, 0, &mut parts) == 0
            || parts.dwHostNameLength == 0
            || parts.dwUrlPathLength == 0
        {
            return Err(Failure::Stop);
        }
        let mut host =
            std::slice::from_raw_parts(parts.lpszHostName, parts.dwHostNameLength as usize)
                .to_vec();
        host.push(0);
        let mut path =
            std::slice::from_raw_parts(parts.lpszUrlPath, parts.dwUrlPathLength as usize).to_vec();
        if parts.dwExtraInfoLength > 0 {
            path.extend_from_slice(std::slice::from_raw_parts(
                parts.lpszExtraInfo,
                parts.dwExtraInfoLength as usize,
            ));
        }
        path.push(0);
        let session = Handle::own(WinHttpOpen(
            w!("EonLociMap"),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            null(),
            null(),
            0,
        ))?;
        if WinHttpSetTimeouts(session.0, 3000, 5000, 5000, 5000) == 0 {
            return Err(Failure::Stop);
        }
        let connection = Handle::own(WinHttpConnect(session.0, host.as_ptr(), parts.nPort, 0))?;
        let flags = if url.starts_with("https://") {
            WINHTTP_FLAG_SECURE
        } else {
            0
        };
        let request = Handle::own(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            path.as_ptr(),
            null(),
            null(),
            null(),
            flags,
        ))?;
        request.option(
            WINHTTP_OPTION_REDIRECT_POLICY,
            WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
        )?;
        request.option(
            WINHTTP_OPTION_DISABLE_FEATURE,
            WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_COOKIES,
        )?;
        if stop.load(Ordering::Relaxed) {
            return Err(Failure::Stop);
        }
        if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(request.0, null_mut()) == 0
        {
            return Err(Failure::Retry(0));
        }
        match request.number(WINHTTP_QUERY_STATUS_CODE) {
            Some(200) => {}
            Some(408 | 429 | 500 | 502 | 503 | 504) => {
                return Err(Failure::Retry(
                    u64::from(request.number(WINHTTP_QUERY_RETRY_AFTER).unwrap_or(0)) * 1000,
                ));
            }
            _ => return Err(Failure::Stop),
        }
        let mut body = Vec::new();
        let mut chunk = [0u8; 16384];
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err(Failure::Stop);
            }
            if started.elapsed() > Duration::from_secs(15) {
                return Err(Failure::Retry(0));
            }
            let mut n = 0;
            if WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut n,
            ) == 0
            {
                return Err(Failure::Retry(0));
            }
            if n == 0 {
                return Ok(body);
            }
            if body.len() + n as usize > MAX_FILE {
                return Err(Failure::Stop);
            }
            body.extend_from_slice(&chunk[..n as usize]);
        }
    }
}
