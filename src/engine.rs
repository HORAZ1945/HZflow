use crate::config::ModelChoice;
use libloading::{Library, Symbol};
use serde_json::Value;
use std::ffi::{c_char, c_float, c_int, c_void, CStr, CString};
use std::fs;
use std::path::{Path, PathBuf};

type FnVersion = unsafe extern "C" fn() -> u32;
type FnLoadFile =
    unsafe extern "C" fn(*const c_char, *const c_char, *mut c_char, usize) -> *mut c_void;
type FnFreeModels = unsafe extern "C" fn(*mut c_void);

type FnFileNew =
    unsafe extern "C" fn(*mut c_void, *const c_char, u32, *mut c_char, usize) -> *mut c_void;
type FnFilePush = unsafe extern "C" fn(*mut c_void, *const c_float, usize);
type FnFileNext = unsafe extern "C" fn(*mut c_void) -> *const c_char;
type FnFileFinish = unsafe extern "C" fn(*mut c_void);
type FnFileFree = unsafe extern "C" fn(*mut c_void);

type FnLidLoad = unsafe extern "C" fn(*const u8, usize) -> *mut c_void;
type FnLidDetect = unsafe extern "C" fn(
    *mut c_void,
    *const c_float,
    usize,
    *const c_char,
    *mut c_char,
    usize,
    *mut c_float,
) -> c_int;
type FnLidFree = unsafe extern "C" fn(*mut c_void);

pub struct TranscribeOutput {
    pub text: String,
    pub detected_lang: String,
}

pub struct TinyAsrEngine {
    _lib: Option<Library>,
    models: *mut c_void,
    lid: *mut c_void,
    loaded_model: Option<ModelChoice>,
    pub api_version: Option<u32>,
    pub lid_available: bool,
    pub last_status: String,
    pub available: bool,
}

unsafe impl Send for TinyAsrEngine {}

impl TinyAsrEngine {
    pub fn new() -> Self {
        Self {
            _lib: None,
            models: std::ptr::null_mut(),
            lid: std::ptr::null_mut(),
            loaded_model: None,
            api_version: None,
            lid_available: false,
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
        let lid_path = Self::models_dir().join("tinylid.bin");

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

            // Optional TinyLID language detector for automatic Persian/English switching
            let mut lid_ptr = std::ptr::null_mut();
            let mut lid_ok = false;
            if lid_path.exists() {
                if let (Ok(bytes), Ok(lid_load)) =
                    (fs::read(&lid_path), lib.get::<Symbol<FnLidLoad>>(b"tinylid_load\0"))
                {
                    let p = lid_load(bytes.as_ptr(), bytes.len());
                    if !p.is_null() {
                        lid_ptr = p;
                        lid_ok = true;
                    }
                }
            }

            self.models = models;
            self.lid = lid_ptr;
            self.lid_available = lid_ok;
            self.loaded_model = Some(model);
            self._lib = Some(lib);
            self.available = true;
            self.last_status = if lid_ok {
                format!("Loaded {} + TinyLID Auto-Detect", model.filename())
            } else {
                format!("Loaded {} (offline)", model.filename())
            };
        }

        Ok(())
    }

    fn detect_lang(&self, samples: &[f32], model: ModelChoice) -> String {
        if model == ModelChoice::Fa {
            return "fa".to_string();
        }
        if !self.lid.is_null() {
            if let Some(lib) = self._lib.as_ref() {
                unsafe {
                    if let Ok(detect_fn) = lib.get::<Symbol<FnLidDetect>>(b"tinylid_detect\0") {
                        let allowed = CString::new("fa,en").unwrap();
                        let mut out_buf = vec![0u8; 32];
                        let mut prob: c_float = 0.0;
                        // Feed up to first 6 seconds for fast initial language lock
                        let slice_len = samples.len().min(16_000 * 6);
                        let rc = detect_fn(
                            self.lid,
                            samples.as_ptr(),
                            slice_len,
                            allowed.as_ptr(),
                            out_buf.as_mut_ptr() as *mut c_char,
                            out_buf.len(),
                            &mut prob,
                        );
                        if rc == 1 {
                            let code = CStr::from_ptr(out_buf.as_ptr() as *const c_char)
                                .to_string_lossy()
                                .trim()
                                .to_lowercase();
                            if code == "fa" || code == "en" {
                                return code;
                            }
                        }
                    }
                }
            }
        }
        // Fallback if TinyLID is absent
        "fa".to_string()
    }

    pub fn transcribe(&self, samples: &[f32], lang_pref: &str) -> Result<TranscribeOutput, String> {
        // Guard accidental brief taps (< 0.25s at 16kHz)
        if samples.len() < 4_000 {
            return Ok(TranscribeOutput {
                text: String::new(),
                detected_lang: String::new(),
            });
        }

        let Some(lib) = self._lib.as_ref() else {
            return Err("TinyASR library not loaded".to_string());
        };
        if self.models.is_null() {
            return Err("TinyASR model not loaded".to_string());
        }

        let model = self.loaded_model.unwrap_or(ModelChoice::EnFa);
        let active_lang = if lang_pref.eq_ignore_ascii_case("auto") {
            self.detect_lang(samples, model)
        } else if lang_pref.eq_ignore_ascii_case("en") {
            "en".to_string()
        } else {
            "fa".to_string()
        };

        unsafe {
            let file_new: Symbol<FnFileNew> = lib
                .get(b"tinyasr_file_new\0")
                .map_err(|e| format!("Missing tinyasr_file_new: {e}"))?;
            let file_push: Symbol<FnFilePush> = lib
                .get(b"tinyasr_file_push\0")
                .map_err(|e| format!("Missing tinyasr_file_push: {e}"))?;
            let file_next: Symbol<FnFileNext> = lib
                .get(b"tinyasr_file_next\0")
                .map_err(|e| format!("Missing tinyasr_file_next: {e}"))?;
            let file_finish: Symbol<FnFileFinish> = lib
                .get(b"tinyasr_file_finish\0")
                .map_err(|e| format!("Missing tinyasr_file_finish: {e}"))?;
            let file_free: Symbol<FnFileFree> = lib
                .get(b"tinyasr_file_free\0")
                .map_err(|e| format!("Missing tinyasr_file_free: {e}"))?;

            let c_lang = CString::new(active_lang.as_str())
                .unwrap_or_else(|_| CString::new("fa").unwrap());
            let mut err_buf = vec![0u8; 512];

            // beam = 0 uses TinyASR default beam (4) for accurate full-context decoding
            let ctx = file_new(
                self.models,
                c_lang.as_ptr(),
                0,
                err_buf.as_mut_ptr() as *mut c_char,
                err_buf.len(),
            );

            if ctx.is_null() {
                let err_msg = CStr::from_ptr(err_buf.as_ptr() as *const c_char)
                    .to_string_lossy()
                    .into_owned();
                return Err(format!("Failed to start TinyASR decoder: {err_msg}"));
            }

            let mut parts: Vec<String> = Vec::new();

            // Push PCM in 4096-sample chunks (~256ms) and drain any ready JSON segments
            for chunk in samples.chunks(4096) {
                file_push(ctx, chunk.as_ptr(), chunk.len());
                drain_segments(&file_next, ctx, &mut parts);
            }

            // Flush trailing audio and drain remaining segments
            file_finish(ctx);
            drain_segments(&file_next, ctx, &mut parts);

            file_free(ctx);

            let combined = parts
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" ");

            Ok(TranscribeOutput {
                text: combined,
                detected_lang: active_lang,
            })
        }
    }

    pub fn unload(&mut self) {
        if let Some(lib) = self._lib.as_ref() {
            unsafe {
                if !self.lid.is_null() {
                    if let Ok(free_lid) = lib.get::<Symbol<FnLidFree>>(b"tinylid_free\0") {
                        free_lid(self.lid);
                    }
                    self.lid = std::ptr::null_mut();
                }
                if !self.models.is_null() {
                    if let Ok(free_fn) = lib.get::<Symbol<FnFreeModels>>(b"tinyasr_free\0") {
                        free_fn(self.models);
                    }
                    self.models = std::ptr::null_mut();
                }
            }
        }
        self.models = std::ptr::null_mut();
        self.lid = std::ptr::null_mut();
        self.lid_available = false;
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

unsafe fn drain_segments(
    file_next: &Symbol<FnFileNext>,
    ctx: *mut c_void,
    out: &mut Vec<String>,
) {
    loop {
        let ptr = unsafe { file_next(ctx) };
        if ptr.is_null() {
            break;
        }
        let raw = unsafe { CStr::from_ptr(ptr) }.to_string_lossy();
        extract_json_texts(&raw, out);
    }
}

fn extract_json_texts(raw: &str, out: &mut Vec<String>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }
    if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
        match val {
            Value::Array(items) => {
                for item in items {
                    if let Some(t) = item.get("text").and_then(|v| v.as_str()) {
                        let s = t.trim();
                        if !s.is_empty() {
                            out.push(s.to_string());
                        }
                    }
                }
            }
            Value::Object(map) => {
                if let Some(t) = map.get("text").and_then(|v| v.as_str()) {
                    let s = t.trim();
                    if !s.is_empty() {
                        out.push(s.to_string());
                    }
                }
            }
            Value::String(s) => {
                let st = s.trim();
                if !st.is_empty() {
                    out.push(st.to_string());
                }
            }
            _ => {}
        }
    } else {
        out.push(trimmed.to_string());
    }
}

fn path_to_str(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
