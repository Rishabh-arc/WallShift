//! Power and sleep helpers.

use std::time::Duration;

/// A gap between two scheduler ticks longer than this means the machine slept
/// or hibernated (normal ticks are one second apart).
const WAKE_GAP: Duration = Duration::from_secs(60);

/// True when the machine is running on battery power. Unknown state counts as
/// plugged in so rotation is never paused by accident.
pub fn is_on_battery() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        let ok = unsafe { GetSystemPowerStatus(&mut status).is_ok() };
        if ok {
            // ACLineStatus: 0 = battery, 1 = AC, 255 = unknown.
            status.ACLineStatus == 0
        } else {
            false
        }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Whether `gap` between two ticks looks like the machine woke from sleep.
pub fn is_wake_gap(gap: Duration) -> bool {
    gap > WAKE_GAP
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wake_gap_is_detected() {
        assert!(is_wake_gap(Duration::from_secs(61)));
        assert!(!is_wake_gap(Duration::from_secs(60)));
        assert!(!is_wake_gap(Duration::from_secs(1)));
    }

    #[test]
    fn battery_check_does_not_panic() {
        let _ = is_on_battery();
    }
}
