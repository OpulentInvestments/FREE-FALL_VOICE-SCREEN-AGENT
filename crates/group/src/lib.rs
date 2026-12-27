//! A program that ends with this one, also after a crash.
#![cfg(windows)]

use std::{io, os::windows::io::AsRawHandle, process::Child};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    },
};

/// Windows ends every process in it as soon as this is dropped.
pub struct Group(HANDLE);

// SAFETY: the handle is only closed, and only once.
unsafe impl Send for Group {}
// SAFETY: nothing can be done with a shared one.
unsafe impl Sync for Group {}

impl Group {
    pub fn of(child: &Child) -> io::Result<Group> {
        // SAFETY: the structure lives until the call is over, and the handle of the process as long as the process itself.
        unsafe {
            let group = Group(CreateJobObjectW(None, None)?);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                group.0,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )?;
            AssignProcessToJobObject(group.0, HANDLE(child.as_raw_handle()))?;
            Ok(group)
        }
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        // SAFETY: nobody uses it any more.
        unsafe { _ = CloseHandle(self.0) };
    }
}
