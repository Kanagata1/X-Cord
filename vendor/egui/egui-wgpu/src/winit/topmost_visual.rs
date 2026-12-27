
use core::ffi::c_void;

use epaint::mutex::Mutex;

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::DirectComposition::{IDCompositionDevice, IDCompositionTarget};
use windows::core::Interface as _;
use winit::raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle};

#[derive(Debug, thiserror::Error)]
pub enum TopmostVisualError {
    #[error(transparent)]
    Handle(#[from] HandleError),

    #[error("The window has no Win32 handle")]
    NotWin32,

    #[error("DirectComposition failed: {0}")]
    DirectComposition(#[from] windows::core::Error),

    #[error(transparent)]
    CreateSurface(#[from] wgpu::CreateSurfaceError),

    #[error("The wgpu adapter can't present to a DirectComposition visual. That needs DX12")]
    UnsupportedAdapter,
}

pub struct TopmostVisual(Mutex<Inner>);

struct Inner {
    device: IDCompositionDevice,

    _target: IDCompositionTarget,
}

// SAFETY: windows-rs doesn't mark these interfaces as `Send`, because they aren't agile.
// But they aren't tied to a COM apartment, since we don't create them through COM.
// wgpu-hal moves its own DirectComposition objects between threads the same way.
// The mutex makes sure only one thread uses them at a time.
unsafe impl Send for Inner {}

impl TopmostVisual {
    pub fn create_surface(
        instance: &wgpu::Instance,
        adapter: Option<&wgpu::Adapter>,
        window: &impl HasWindowHandle,
    ) -> Result<(wgpu::Surface<'static>, Self), TopmostVisualError> {
        profiling::function_scope!();

        let RawWindowHandle::Win32(handle) = window.window_handle()?.as_raw() else {
            return Err(TopmostVisualError::NotWin32);
        };
        let hwnd = HWND(handle.hwnd.get() as *mut c_void);

        // SAFETY: COM calls on the objects created here, and on a live window.
        let (device, target, visual) = unsafe {
            let device = create_device()?;
            let topmost = true;
            let target = device.CreateTargetForHwnd(hwnd, topmost)?;
            let visual = device.CreateVisual()?;
            target.SetRoot(&visual)?;
            (device, target, visual)
        };

        // SAFETY: `visual` is a live `IDCompositionVisual`. The surface keeps its own reference.
        let surface = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CompositionVisual(
                visual.as_raw(),
            ))
        }?;
        if adapter.is_some_and(|adapter| !adapter.is_surface_supported(&surface)) {
            return Err(TopmostVisualError::UnsupportedAdapter);
        }

        let topmost_visual = Self(Mutex::new(Inner {
            device,
            _target: target,
        }));
        Ok((surface, topmost_visual))
    }

    pub fn commit(&self) -> windows::core::Result<()> {
        // SAFETY: A COM call without arguments on a live device.
        unsafe { self.0.lock().device.Commit() }
    }
}

fn create_device() -> windows::core::Result<IDCompositionDevice> {
    use windows::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    use windows::core::{GUID, HRESULT, s, w};

    type CreateDevice2 = unsafe extern "system" fn(
        rendering_device: *mut c_void,
        iid: *const GUID,
        device: *mut *mut c_void,
    ) -> HRESULT;

    // SAFETY: `dcomp.dll` exports `DCompositionCreateDevice2` with the signature above. The
    // library is never freed, so the function stays valid. With a null rendering device, the
    // function creates a device that hosts swap chains, and returns it as the given interface.
    unsafe {
        let dcomp = LoadLibraryExW(w!("dcomp.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        let create_device = GetProcAddress(dcomp, s!("DCompositionCreateDevice2"))
            .ok_or_else(windows::core::Error::from_thread)?;
        let create_device = core::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            CreateDevice2,
        >(create_device);

        let mut device = core::ptr::null_mut();
        create_device(core::ptr::null_mut(), &IDCompositionDevice::IID, &raw mut device).ok()?;
        Ok(IDCompositionDevice::from_raw(device))
    }
}
