#[cfg(target_os = "android")]
use std::ffi::CString;

#[cfg(target_os = "android")]
#[link(name = "log")]
extern "C" {
    fn __android_log_write(
        prio: i32,
        tag: *const std::os::raw::c_char,
        text: *const std::os::raw::c_char,
    ) -> i32;
}

#[cfg(target_os = "android")]
const ANDROID_LOG_DEBUG: i32 = 3;
#[cfg(target_os = "android")]
const ANDROID_LOG_INFO: i32 = 4;
#[cfg(target_os = "android")]
const ANDROID_LOG_WARN: i32 = 5;
#[cfg(target_os = "android")]
const ANDROID_LOG_ERROR: i32 = 6;

#[cfg(target_os = "android")]
pub fn log_android(prio: i32, tag: &str, msg: &str) {
    if let (Ok(c_tag), Ok(c_msg)) = (CString::new(tag), CString::new(msg)) {
        unsafe {
            __android_log_write(prio, c_tag.as_ptr(), c_msg.as_ptr());
        }
    }
}

pub fn log_info(tag: &str, msg: &str) {
    tracing::info!("[{tag}] {msg}");
    #[cfg(target_os = "android")]
    log_android(ANDROID_LOG_INFO, tag, msg);
}

pub fn log_warn(tag: &str, msg: &str) {
    tracing::warn!("[{tag}] {msg}");
    #[cfg(target_os = "android")]
    log_android(ANDROID_LOG_WARN, tag, msg);
}

pub fn log_error(tag: &str, msg: &str) {
    tracing::error!("[{tag}] {msg}");
    #[cfg(target_os = "android")]
    log_android(ANDROID_LOG_ERROR, tag, msg);
}

pub fn log_debug(tag: &str, msg: &str) {
    tracing::debug!("[{tag}] {msg}");
    #[cfg(target_os = "android")]
    log_android(ANDROID_LOG_DEBUG, tag, msg);
}
