//! Whether the operating system is protecting keyboard entry right now.

/// Whether an application asked for secure keyboard entry, as password fields do.
///
/// It is one global flag: it names no application and no key, and while it is set
/// the system keeps keys from the input service altogether. An application may
/// also hold it for other reasons or forget to release it, so a caller has to
/// bound whatever it does with it.
///
/// Windows has no equivalent flag, so it is always `false` there.
pub fn secure_input_is_enabled() -> bool {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: the function takes no arguments and only reads process-independent
        // window server state.
        unsafe { IsSecureEventInputEnabled() != 0 }
    }
    #[cfg(target_os = "windows")]
    {
        false
    }
}

#[cfg(target_os = "macos")]
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}
