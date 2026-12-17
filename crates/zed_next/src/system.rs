/// Whether "Reduce motion" is on in the system's accessibility settings.
#[cfg(target_os = "macos")]
pub fn system_reduces_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// Whether "Reduce motion" is on in the system's accessibility settings.
#[cfg(not(target_os = "macos"))]
pub fn system_reduces_motion() -> bool {
    false
}
