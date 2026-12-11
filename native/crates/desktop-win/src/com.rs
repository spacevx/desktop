use windows::{
    Win32::{
        Foundation::RPC_E_CHANGED_MODE,
        System::Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
        },
    },
    core::Result as ComResult,
};

pub(crate) struct Apartment {
    is_owned: bool,
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.is_owned {
            leave_apartment();
        }
    }
}

#[expect(
    unsafe_code,
    reason = "CoInitializeEx takes no pointer here and is balanced by CoUninitialize when the returned guard drops"
)]
pub(crate) fn enter_apartment() -> ComResult<Apartment> {
    let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    if result == RPC_E_CHANGED_MODE {
        return Ok(Apartment { is_owned: false });
    }
    result.ok()?;
    Ok(Apartment { is_owned: true })
}

#[expect(
    unsafe_code,
    reason = "only called by the guard of a successful CoInitializeEx on the same thread"
)]
fn leave_apartment() {
    unsafe { CoUninitialize() };
}
