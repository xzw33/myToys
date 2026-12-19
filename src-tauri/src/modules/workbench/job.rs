use std::ffi::c_void;
use std::sync::Mutex;
use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};

/// Job Object 句柄：KILL_ON_JOB_CLOSE，句柄关闭时整棵进程树被终止
pub struct JobHandle {
    raw: isize,
}

unsafe impl Send for JobHandle {}
unsafe impl Sync for JobHandle {}

impl JobHandle {
    pub fn create() -> Result<Self, String> {
        unsafe {
            let job = CreateJobObjectW(None, None).map_err(|e| e.to_string())?;
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let result = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if let Err(e) = result {
                let code = GetLastError();
                let _ = CloseHandle(job);
                return Err(format!("{e} (错误码 {})", code.0));
            }
            Ok(Self { raw: job.0 as isize })
        }
    }

    fn handle(&self) -> HANDLE {
        HANDLE(self.raw as *mut c_void)
    }

    pub fn assign(&self, process: HANDLE) -> Result<(), String> {
        unsafe { AssignProcessToJobObject(self.handle(), process).map_err(|e| e.to_string()) }
    }

    pub fn terminate(&self) {
        unsafe {
            let _ = TerminateJobObject(self.handle(), 1);
        }
    }
}

impl Drop for JobHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle());
        }
    }
}

static KEEP_ALIVE_JOBS: Mutex<Vec<JobHandle>> = Mutex::new(Vec::new());

/// 正常结束的脚本继续保留 Job 句柄，使脚本用 Start-Process 脱离的进程可继续运行；
/// 工作台退出时所有句柄随进程关闭，Job 内进程一并结束（有意为之）。
pub fn keep_alive(job: JobHandle) {
    if let Ok(mut guard) = KEEP_ALIVE_JOBS.lock() {
        guard.push(job);
    }
}
