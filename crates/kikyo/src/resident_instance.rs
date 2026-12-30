use std::io;

pub(crate) struct ResidentInstance {
    _handle: std::os::windows::io::OwnedHandle,
}

impl ResidentInstance {
    pub(crate) fn acquire() -> Result<Self, io::Error> {
        let guard =
            Self::try_acquire(r"Local\popstar.Resident.48CE9DD2-1278-4795-98F8-8AD1C441618D")?;
        guard.ok_or_else(|| {
            io::Error::new(io::ErrorKind::AlreadyExists, "popstar is already running")
        })
    }

    fn try_acquire(name: &str) -> io::Result<Option<Self>> {
        use std::os::windows::io::{FromRawHandle, OwnedHandle};
        use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
        use windows_sys::Win32::System::Threading::CreateMutexW;

        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // Use the lifetime of the named object for exclusion. No thread owns the mutex.
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        Ok((!exists).then_some(Self { _handle: handle }))
    }
}
