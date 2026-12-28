use std::process::Child;

#[cfg(windows)]
pub(super) struct Laisse {
    travail: std::os::windows::io::OwnedHandle,
    envois: parking_lot::Mutex<usize>,
}

#[cfg(windows)]
impl Laisse {
    pub fn tenir(enfant: &Child) -> Option<Self> {
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW};
        let travail = unsafe {
            let brut = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if brut.is_null() {
                return None;
            }
            OwnedHandle::from_raw_handle(brut)
        };
        let laisse = Laisse {
            travail,
            envois: parking_lot::Mutex::new(0),
        };
        let tenu = laisse.regler(true)
            && unsafe {
                AssignProcessToJobObject(laisse.travail.as_raw_handle(), enfant.as_raw_handle())
            } != 0;
        tenu.then_some(laisse)
    }

    fn regler(&self, tuer_a_la_fin: bool) -> bool {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::{
            JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        let mut limites = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        if tuer_a_la_fin {
            limites.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        }
        unsafe {
            SetInformationJobObject(
                self.travail.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                std::ptr::from_ref(&limites).cast(),
                size_of_val(&limites) as u32,
            ) != 0
        }
    }

    pub fn lacher(&self) {
        let mut envois = self.envois.lock();
        *envois += 1;
        if *envois == 1 {
            self.regler(false);
        }
    }

    pub fn reprendre(&self) {
        let mut envois = self.envois.lock();
        *envois = envois.saturating_sub(1);
        if *envois == 0 {
            self.regler(true);
        }
    }
}

#[cfg(not(windows))]
pub(super) struct Laisse;

#[cfg(not(windows))]
impl Laisse {
    pub fn tenir(_: &Child) -> Option<Self> {
        None
    }
    pub fn lacher(&self) {}
    pub fn reprendre(&self) {}
}

#[cfg(windows)]
pub(super) fn attendre_la_fin(pid: u32) {
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE,
    };
    let vu = unsafe {
        let processus = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if processus.is_null() {
            GetLastError() == ERROR_INVALID_PARAMETER
        } else {
            let fini = WaitForSingleObject(processus, INFINITE) == WAIT_OBJECT_0;
            CloseHandle(processus);
            fini
        }
    };
    if !vu {
        loop {
            std::thread::park();
        }
    }
}

#[cfg(not(windows))]
pub(super) fn attendre_la_fin(pid: u32) {
    let processus = std::path::PathBuf::from(format!("/proc/{pid}"));
    while processus.exists() {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::time::Duration;

    fn patient() -> Child {
        Command::new("cmd")
            .arg("/k")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    }

    #[test]
    fn l_enfant_part_avec_l_application_sauf_pendant_un_envoi() {
        let mut enfant = patient();
        let laisse = Laisse::tenir(&enfant).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert!(enfant.try_wait().unwrap().is_none());
        drop(laisse);
        enfant.wait().unwrap();

        let mut enfant = patient();
        let laisse = Laisse::tenir(&enfant).unwrap();
        laisse.lacher();
        laisse.lacher();
        laisse.reprendre();
        drop(laisse);
        std::thread::sleep(Duration::from_secs(1));
        assert!(enfant.try_wait().unwrap().is_none(), "un envoi continue");
        enfant.kill().unwrap();
        enfant.wait().unwrap();

        let mut enfant = patient();
        let laisse = Laisse::tenir(&enfant).unwrap();
        laisse.lacher();
        laisse.reprendre();
        drop(laisse);
        enfant.wait().unwrap();
    }
}
