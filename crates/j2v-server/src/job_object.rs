#[cfg(windows)]
pub struct ServerJobObject {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
impl ServerJobObject {
    pub fn new() -> Option<Self> {
        use windows_sys::Win32::Foundation::*;
        use windows_sys::Win32::System::JobObjects::*;

        unsafe {
            let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if handle.is_null() {
                return None;
            }

            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

            let res = SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );

            if res == 0 {
                CloseHandle(handle);
                return None;
            }

            Some(Self { handle })
        }
    }

    pub fn assign_process(&self, process_handle: windows_sys::Win32::Foundation::HANDLE) -> bool {
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
        unsafe {
            AssignProcessToJobObject(self.handle, process_handle) != 0
        }
    }

    pub fn assign_child(&self, child: &tokio::process::Child) -> bool {
        if let Some(raw_handle) = child.raw_handle() {
            self.assign_process(raw_handle as windows_sys::Win32::Foundation::HANDLE)
        } else {
            false
        }
    }
}

#[cfg(windows)]
unsafe impl Send for ServerJobObject {}
#[cfg(windows)]
unsafe impl Sync for ServerJobObject {}

#[cfg(windows)]
impl Drop for ServerJobObject {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        unsafe {
            if !self.handle.is_null() {
                CloseHandle(self.handle);
            }
        }
    }
}

#[cfg(not(windows))]
pub struct ServerJobObject;

#[cfg(not(windows))]
impl ServerJobObject {
    pub fn new() -> Option<Self> {
        None
    }
    pub fn assign_child(&self, _child: &tokio::process::Child) -> bool {
        false
    }
}
