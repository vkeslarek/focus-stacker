//! The Windows console: a GUI-subsystem process attaches to its parent's console so the
//! command line can print.

/// The console of the process that started the application.
pub struct WindowsConsole;

impl WindowsConsole {
    /// The writer for CLI output: the inherited standard output when it is redirected,
    /// else the parent's console, else standard output.
    pub fn output() -> Box<dyn std::io::Write> {
        unsafe extern "system" {
            fn AttachConsole(process_id: u32) -> i32;
            fn GetStdHandle(which: u32) -> *mut std::ffi::c_void;
        }
        const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
        const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
        // SAFETY: plain Win32 calls with no pointers passed in.
        let inherited = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
        if inherited.is_null() || inherited as isize == -1 {
            // SAFETY: as above; failure just means there is no parent console.
            unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
            if let Ok(console) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
                return Box::new(console);
            }
        }
        Box::new(std::io::stdout())
    }
}
