#[cfg(windows)]
pub fn partir_ensemble() {
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut limites = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limites.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    unsafe {
        let travail = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        SetInformationJobObject(
            travail,
            JobObjectExtendedLimitInformation,
            std::ptr::from_ref(&limites).cast(),
            size_of_val(&limites) as u32,
        );
        AssignProcessToJobObject(travail, GetCurrentProcess());
    }
}

#[cfg(not(windows))]
pub fn partir_ensemble() {}
