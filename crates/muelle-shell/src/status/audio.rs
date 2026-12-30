//! Share the same speaker controls between the retained menu bar watcher
//! and the Control Center's one-off requests.
use super::Volume;
use windows::{
    Win32::{
        Media::Audio::{
            Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole,
            eRender,
        },
        System::Com::{CLSCTX_ALL, CoCreateInstance},
    },
    core::Result,
};

pub enum AudioAction {
    Read,
    SetPercent(u8),
    ToggleMute,
}

/// One operation on the current default speaker, on a COM-initialized thread.
/// The returned level comes from that same device. Do not retry an edit on
/// another device if the first one goes away mid-operation.
pub fn output_volume(action: AudioAction) -> Result<Volume> {
    // SAFETY: All three COM interfaces remain on the caller's initialized
    // apartment and are released here. No callback outlives the operation.
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let endpoint = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)?;
        transact(&endpoint, action)
    }
}

pub(super) trait Endpoint {
    fn scalar(&self) -> Result<f32>;
    fn muted(&self) -> Result<bool>;
    fn set_scalar(&self, value: f32) -> Result<()>;
    fn set_muted(&self, muted: bool) -> Result<()>;
}

impl Endpoint for IAudioEndpointVolume {
    fn scalar(&self) -> Result<f32> {
        // SAFETY: Query a live endpoint on its COM thread.
        unsafe { self.GetMasterVolumeLevelScalar() }
    }

    fn muted(&self) -> Result<bool> {
        // SAFETY: Same apartment and live endpoint as above.
        unsafe { Ok(self.GetMute()?.as_bool()) }
    }

    fn set_scalar(&self, value: f32) -> Result<()> {
        // SAFETY: The event context is optional. The caller clamps the scalar.
        unsafe { self.SetMasterVolumeLevelScalar(value, std::ptr::null()) }
    }

    fn set_muted(&self, muted: bool) -> Result<()> {
        // SAFETY: Update this endpoint on its owning apartment, no context.
        unsafe { self.SetMute(muted, std::ptr::null()) }
    }
}

fn transact(endpoint: &impl Endpoint, action: AudioAction) -> Result<Volume> {
    match action {
        AudioAction::Read => {}
        AudioAction::SetPercent(percent) => set_percent(endpoint, percent)?,
        AudioAction::ToggleMute => toggle_mute(endpoint)?,
    }
    read(endpoint)
}

pub(super) fn read(endpoint: &impl Endpoint) -> Result<Volume> {
    let scalar = endpoint.scalar()?;
    let level = match scalar {
        l if l < 0.01 => 0,
        l if l < 0.34 => 1,
        l if l < 0.67 => 2,
        _ => 3,
    };
    Ok(Volume {
        muted: endpoint.muted()?,
        level,
        percent: (scalar.clamp(0.0, 1.0) * 100.0).round() as u8,
    })
}

pub(super) fn set_percent(endpoint: &impl Endpoint, percent: u8) -> Result<()> {
    endpoint.set_scalar(f32::from(percent.min(100)) / 100.0)?;
    if percent > 0 && endpoint.muted()? {
        endpoint.set_muted(false)?;
    }
    Ok(())
}

pub(super) fn toggle_mute(endpoint: &impl Endpoint) -> Result<()> {
    endpoint.set_muted(!endpoint.muted()?)
}

#[cfg(test)]
mod tests;
