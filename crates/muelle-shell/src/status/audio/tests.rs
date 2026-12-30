use super::*;
use std::cell::Cell;
use windows::Win32::Foundation::E_FAIL;
use windows::core::Error;

struct Fake {
    scalar: Cell<f32>,
    muted: Cell<bool>,
    writes: Cell<usize>,
    disconnected: bool,
}

impl Fake {
    fn new(level: f32, muted: bool) -> Self {
        Self {
            scalar: Cell::new(level),
            muted: Cell::new(muted),
            writes: Cell::new(0),
            disconnected: false,
        }
    }

    fn check(&self) -> Result<()> {
        if self.disconnected {
            return Err(Error::from_hresult(E_FAIL));
        }
        Ok(())
    }
}

impl Endpoint for Fake {
    fn scalar(&self) -> Result<f32> {
        self.check()?;
        Ok(self.scalar.get())
    }

    fn muted(&self) -> Result<bool> {
        self.check()?;
        Ok(self.muted.get())
    }

    fn set_scalar(&self, value: f32) -> Result<()> {
        self.check()?;
        self.writes.set(self.writes.get() + 1);
        self.scalar.set(value);
        Ok(())
    }

    fn set_muted(&self, muted: bool) -> Result<()> {
        self.check()?;
        self.writes.set(self.writes.get() + 1);
        self.muted.set(muted);
        Ok(())
    }
}

#[test]
fn reading_the_output_does_not_write_or_change_mute() -> Result<()> {
    for (scalar, level, percent) in [
        (0.0, 0, 0),
        (0.01, 1, 1),
        (0.34, 2, 34),
        (0.665, 2, 67),
        (0.67, 3, 67),
        (1.0, 3, 100),
    ] {
        let endpoint = Fake::new(scalar, true);
        let observed = transact(&endpoint, AudioAction::Read)?;
        assert_eq!(
            observed,
            Volume {
                muted: true,
                level,
                percent
            }
        );
        assert_eq!(endpoint.writes.get(), 0);
    }
    Ok(())
}

#[test]
fn unmute_only_on_a_positive_commit_and_report_the_readback() -> Result<()> {
    let endpoint = Fake::new(0.55, true);
    let silent = transact(&endpoint, AudioAction::SetPercent(0))?;
    assert_eq!((silent.percent, silent.muted), (0, true));
    assert_eq!(endpoint.writes.get(), 1);
    let adjusted = transact(&endpoint, AudioAction::SetPercent(44))?;
    assert_eq!((adjusted.percent, adjusted.muted), (44, false));
    assert_eq!(endpoint.writes.get(), 3);
    let loudest = transact(&endpoint, AudioAction::SetPercent(100))?;
    assert_eq!((loudest.percent, loudest.muted), (100, false));
    assert_eq!(endpoint.writes.get(), 4);
    Ok(())
}

#[test]
fn toggling_mute_leaves_the_level_alone() -> Result<()> {
    let endpoint = Fake::new(0.37, false);
    for expected in [true, false] {
        let result = transact(&endpoint, AudioAction::ToggleMute)?;
        assert_eq!((result.percent, result.muted), (37, expected));
    }
    assert_eq!(endpoint.writes.get(), 2);
    Ok(())
}

#[test]
fn a_disconnected_endpoint_never_yields_an_invented_reading() {
    let endpoint = Fake {
        disconnected: true,
        ..Fake::new(0.44, false)
    };
    for action in [
        AudioAction::Read,
        AudioAction::SetPercent(55),
        AudioAction::ToggleMute,
    ] {
        assert!(transact(&endpoint, action).is_err());
    }
    assert_eq!(endpoint.writes.get(), 0);
}

#[test]
#[ignore = "requires a Windows playback device; reads volume only"]
fn read_live_output_repeatedly_without_a_window() -> Result<()> {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: Balance this test thread's successful CoInitializeEx.
            unsafe { CoUninitialize() };
        }
    }
    // SAFETY: Fresh test thread. All interfaces drop before the apartment.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let _apartment = Apartment;
    for _ in 0..30 {
        let sample = output_volume(AudioAction::Read)?;
        assert!(sample.percent <= 100 && sample.level <= 3);
    }
    Ok(())
}
