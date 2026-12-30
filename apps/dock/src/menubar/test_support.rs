//! Compositor tests create real OLE drop targets on the calling thread.
use std::marker::PhantomData;
use windows::Win32::System::{
    Ole::{OleInitialize, OleUninitialize},
    WinRT::{
        CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
        DispatcherQueueOptions,
    },
};

struct Apartment(PhantomData<*mut ()>);

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: The guard cannot cross threads and balances one success.
        unsafe { OleUninitialize() };
    }
}

/// Retain the returned guard until after all windows and visuals have dropped.
pub(super) fn compositor_thread() -> anyhow::Result<impl Sized> {
    // SAFETY: This test creates and owns an STA on its current thread.
    unsafe { OleInitialize(None)? };
    let apartment = Apartment(PhantomData);
    // SAFETY: The current thread owns the queue and has initialized OLE.
    let queue = unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })?
    };
    // Tuple fields drop in order. Release the queue before uninitializing OLE.
    Ok((queue, apartment))
}
