use crate::config::ModelChoice;
use libloading::{Library, Symbol};
use std::ffi::{c_char, c_float, c_void, CStr, CString};
use std::path::{Path, PathBuf};

type FnVersion = unsafe extern "C" fn() -> u32;
type FnLoadFile = unsafe extern "C" fn(*const c_char, *const c_char, *mut c_char, usize) -> *mut c_void;
type FnFreeModels = unsafe extern "C" fn(*mut c_void);
type FnSessionNew = unsafe extern "C" fn(*mut c_void, *const c_char, u32, *mut c_char, usize) -> *mut c_void;
type FnSessionPush = unsafe extern "C" fn(*mut c_void, *const c_float, usize);
type FnSessionFinish = unsafe extern "C" fn(*mut c_void) -> *const c_char;
type FnSessionFree = unsafe extern "C" fn(*mut c_void);

pub struct TinyAsrEngine {
    _lib: Option<Library>,
    models: *mut c_void,
    loaded_model: Option<ModelChoice>,
    pub api_version: Option<u32>,
    pub last_status: String,
    pub available: bool,
}

unsafe impl Send for TinyAsrEngine {}

impl TinyAsrEngine {
    pub fn new() -> Self {
        Self {
            _lib: None,
            models: std::ptr::null_mut(),
            loaded_model: None,
            api_version: None,
            last_status: "Engine not initialized".to_string(),
            available: false,
        }
    }

    pub fn app_dir() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
    }

    pub fn models_dir() -> PathBuf {
        let exe_models = Self::app_dir().join("models");
        if exe_models.exists() {
            exe_models
        } else {
            PathBuf::from("models")
        }
    }

    pub fn dll_path() -> PathBuf {
        let exe_dll = Self::app_dir().join("tinyasr.dll");
        if exe_dll.exists() {
            exe_dll
        } else {
            PathBuf::from("tinyasr.dll")
        }
    }

    pub fn load(&mut self, model: ModelChoice) -> Result<(), String> {
        if self.loaded_model == Some(model) && !self.models.is_null() {
            return Ok(());
        }

        self.unload();

        let dll_path = Self::dll_path();
        if !dll_path.exists() {
            self.available = false;
            let msg = format!("tinyasr.dll not found at {}", dll_path.display());
            self.last_status = msg.clone();
            return Err(msg);
        }

        let asr_path = Self::models_dir().join(model.filename());
        let vad_path = Self::models_dir().join("silero_vad.onnx");

        if !asr_path.exists() {
            self.available = false;
            let msg = format!("Model file missing: {}", asr_path.display());
            self.last_status = msg.clone();
            return Err(msg);
        }
        if !vad_path.exists() {
            self.available = false;
            let msg = format!("VAD file missing: {}", vad_path.display());
            self.last_status = msg.clone();
            return Err(msg);
        }

        unsafe {
            let lib = Library::new(&dll_path)
                .map_err(|e| format!("Failed to load tinyasr.dll: {e}"))?;

            if let Ok(ver_fn) = lib.get::<Symbol<FnVersion>>(b"tinyasr_version\0") {
                self.api_version = Some(ver_fn());
            }

            let load_fn: Symbol<FnLoadFile> = lib
                .get(b"tinyasr_load_file\0")
                .map_err(|e| format!("Missing tinyasr_load_file symbol: {e}"))?;

            let c_asr = CString::new(path_to_str(&asr_path)).map_err(|e| e.to_string())?;
            let c_vad = CString::new(path_to_str(&vad_path)).map_err(|e| e.to_string())?;
            let mut err_buf = vec![0u8; 512];

            let models = load_fn(
                c_asr.as_ptr(),
                c_vad.as_ptr(),
                err_buf.as_mut_ptr() as *mut c_char,
                err_buf.len(),
            );

            if models.is_null() {
                let err_msg = CStr::from_ptr(err_buf.as_ptr() as *const c_char)
                    .to_string_lossy()
                    .into_owned();
                let msg = if err_msg.is_empty() {
                    "tinyasr_load_file returned NULL".to_string()
                } else {
                    err_msg
                };
                self.available = false;
                self.last_status = msg.clone();
                return Err(msg);
            }

            self.models = models;
            self.loaded_model = Some(model);
            self._lib = Some(lib);
            self.available = true;
            self.last_status = format!("Loaded {} (offline)", model.filename());
        }

        Ok(())
    }

    pub fn transcribe(&self, samples: &[f32], lang: &str) -> Result<String, String> {
        if samples.len() < 1600 {
            return Ok(String::new());
        }

        let Some(lib) = self._lib.as_ref() else {
            return Err("TinyASR library not loaded".to_string());
        };
        if self.models.is_null() {
            return Err("TinyASR model not loaded".to_string());
        }

        unsafe {
            let session_new: Symbol<FnSessionNew> = lib
                .get(b"tinyasr_session_new\0")
                .map_err(|e| format!("Missing tinyasr_session_new: {e}"))?;
            let session_push: Symbol<FnSessionPush> = lib
                .get(b"tinyasr_session_push\0")
                .map_err(|e| format!("Missing tinyasr_session_push: {e}"))?;
            let session_finish: Symbol<FnSessionFinish> = lib
                .get(b"tinyasr_session_finish\0")
                .map_err(|e| format!("Missing tinyasr_session_finish: {e}"))?;
            let session_free: Symbol<FnSessionFree> = lib
                .get(b"tinyasr_session_free\0")
                .map_err(|e| format!("Missing tinyasr_session_free: {e}"))?;

            let c_lang = CString::new(lang).unwrap_or_else(|_| CString::new("fa").unwrap());
            let mut err_buf = vec![0u8; 512];

            // beam = 0 (greedy fast decode)
            let session = session_new(
                self.models,
                c_lang.as_ptr(),
                0,
                err_buf.as_mut_ptr() as *mut c_char,
                err_buf.len(),
            );

            if session.is_null() {
                let err_msg = CStr::from_ptr(err_buf.as_ptr() as *const c_char)
                    .to_string_lossy()
                    .into_owned();
                return Err(format!("Failed to start TinyASR session: {err_msg}"));
            }

            // Push audio in 4096-sample chunks (~256ms)
            for chunk in samples.chunks(4096) {
                session_push(session, chunk.as_ptr(), chunk.len());
            }

            let raw_text = session_finish(session);
            let text = if raw_text.is_null() {
                String::new()
            } else {
                CStr::from_ptr(raw_text)
                    .to_string_lossy()
                    .trim()
                    .to_string()
            };

            session_free(session);
            Ok(text)
        }
    }

    pub fn unload(&mut self) {
        if !self.models.is_null() {
            if let Some(lib) = self._lib.as_ref() {
                unsafe {
                    if let Ok(free_fn) = lib.get::<Symbol<FnFreeModels>>(b"tinyasr_free\0") {
                        free_fn(self.models);
                    }
                }
            }
            self.models = std::ptr::null_mut();
        }
        self.loaded_model = None;
        self._lib = None;
        self.available = false;
    }
}

impl Drop for TinyAsrEngine {
    fn drop(&mut self) {
        self.unload();
    }
}

fn path_to_str(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
