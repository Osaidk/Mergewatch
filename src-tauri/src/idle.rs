//! How long since you last used the keyboard or mouse. The engine checks less often while
//! you're away, and the time keeps growing while the computer is locked.

/// Milliseconds since the last keyboard or mouse input, for this session.
#[cfg(windows)]
pub fn idle_ms() -> i64 {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: info is a valid LASTINPUTINFO with cbSize set, as the call requires.
    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return 0;
    }
    // SAFETY: GetTickCount has no preconditions.
    let now = unsafe { GetTickCount() };
    // Both counters wrap after about 49 days, so the difference wraps too.
    i64::from(now.wrapping_sub(info.dwTime))
}

/// Other systems don't report idle time here, so they're never treated as away.
#[cfg(not(windows))]
pub fn idle_ms() -> i64 {
    0
}
