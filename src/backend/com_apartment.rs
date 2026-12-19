use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

// İş parçacığı için STA COM kapsamı; yalnız başarılı başlatma geri alınır
// STA COM scope for the current thread; only a successful initialization is undone
pub struct ComApartment(bool);

impl ComApartment {
    pub fn enter() -> Self {
        // SAFETY: Per-thread COM init; RPC_E_CHANGED_MODE (already MTA) still leaves COM usable.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self(hr.is_ok())
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: Balances the successful CoInitializeEx in `enter` on the same thread.
            unsafe { CoUninitialize() };
        }
    }
}
