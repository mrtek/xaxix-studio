use std::process::{Child, Command};
use std::sync::Mutex;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
use windows::Win32::Foundation::{CloseHandle, HANDLE};
#[cfg(target_os = "windows")]
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
#[cfg(target_os = "windows")]
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE};

pub const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug)]
pub struct JobObjectGuard {
    #[cfg(target_os = "windows")]
    handle: Mutex<Option<usize>>,
}

unsafe impl Send for JobObjectGuard {}
unsafe impl Sync for JobObjectGuard {}

impl JobObjectGuard {
    pub fn new() -> Self {
        #[cfg(target_os = "windows")]
        {
            unsafe {
                match CreateJobObjectW(None, None) {
                    Ok(job) => {
                        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

                        let res = SetInformationJobObject(
                            job,
                            JobObjectExtendedLimitInformation,
                            &info as *const _ as *const std::ffi::c_void,
                            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                        );

                        if let Err(e) = res {
                            eprintln!("[ProcessManager] Failed to set Job Object info: {e}");
                            let _ = CloseHandle(job);
                            Self { handle: Mutex::new(None) }
                        } else {
                            println!("[ProcessManager] Windows Job Object created with KILL_ON_JOB_CLOSE");
                            Self {
                                handle: Mutex::new(Some(job.0 as usize)),
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("[ProcessManager] Failed to create Job Object: {e}");
                        Self { handle: Mutex::new(None) }
                    }
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            Self {}
        }
    }

    pub fn assign_pid(&self, pid: u32) {
        #[cfg(target_os = "windows")]
        {
            if let Ok(lock) = self.handle.lock() {
                if let Some(raw_job) = *lock {
                    let job = HANDLE(raw_job as *mut std::ffi::c_void);
                    unsafe {
                        match OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, false, pid) {
                            Ok(process) => {
                                if let Err(e) = AssignProcessToJobObject(job, process) {
                                    eprintln!("[ProcessManager] AssignProcessToJobObject failed for PID {pid}: {e}");
                                } else {
                                    println!("[ProcessManager] PID {pid} successfully assigned to Job Object");
                                }
                                let _ = CloseHandle(process);
                            }
                            Err(e) => {
                                eprintln!("[ProcessManager] OpenProcess failed for PID {pid}: {e}");
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Drop for JobObjectGuard {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        {
            if let Ok(mut lock) = self.handle.lock() {
                if let Some(raw_job) = lock.take() {
                    unsafe {
                        let _ = CloseHandle(HANDLE(raw_job as *mut std::ffi::c_void));
                    }
                }
            }
        }
    }
}

pub struct ProcessRegistry {
    children: Mutex<Vec<u32>>,
    pub job_guard: JobObjectGuard,
}

impl ProcessRegistry {
    pub fn new() -> Self {
        Self {
            children: Mutex::new(Vec::new()),
            job_guard: JobObjectGuard::new(),
        }
    }

    pub fn register(&self, pid: u32) {
        self.job_guard.assign_pid(pid);
        if let Ok(mut lock) = self.children.lock() {
            if !lock.contains(&pid) {
                lock.push(pid);
            }
        }
    }

    pub fn unregister(&self, pid: u32) {
        if let Ok(mut lock) = self.children.lock() {
            lock.retain(|&p| p != pid);
        }
    }

    pub fn kill_all(&self) {
        if let Ok(mut lock) = self.children.lock() {
            for &pid in lock.iter() {
                kill_pid(pid);
            }
            lock.clear();
        }
    }
}

pub fn configure_hidden_command(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

pub fn configure_hidden_tokio_command(cmd: &mut tokio::process::Command) {
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

pub fn spawn_hidden_process(cmd: &mut Command) -> std::io::Result<Child> {
    configure_hidden_command(cmd);
    cmd.spawn()
}

pub fn kill_pid(pid: u32) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
    }
}

/// Asks Windows to trim the working set of `pid` (via `psapi.dll!EmptyWorkingSet`),
/// returning unused offloaded model pages to the OS immediately on 16–32 GB RAM machines.
pub fn trim_process_working_set(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        use windows::core::{PCSTR, PCWSTR};
        use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        use windows::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION;

        type FnEmptyWorkingSet = unsafe extern "system" fn(HANDLE) -> i32;

        let dll_name: Vec<u16> = "psapi.dll\0".encode_utf16().collect();
        let Ok(module) = (unsafe { LoadLibraryW(PCWSTR(dll_name.as_ptr())) }) else {
            return false;
        };
        let Some(proc_ptr) = (unsafe { GetProcAddress(module, PCSTR(b"EmptyWorkingSet\0".as_ptr())) })
        else {
            return false;
        };
        let empty_ws: FnEmptyWorkingSet = unsafe { std::mem::transmute(proc_ptr) };

        let Ok(proc_handle) = (unsafe {
            OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
        }) else {
            return false;
        };
        let ok = unsafe { empty_ws(proc_handle) } != 0;
        unsafe {
            let _ = CloseHandle(proc_handle);
        }
        ok
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = pid;
        false
    }
}
