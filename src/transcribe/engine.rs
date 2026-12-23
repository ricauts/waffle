//! Runs the GGUF speech models (Cohere, Parakeet, Qwen, Whisper) through `transcribe.cpp`.
//!
//! The library is loaded by a helper process, `waffle.exe --speech-worker <model>`, never by the app
//! itself. The helper loads the model once, answers one speech chunk after another, and exits when it
//! has been idle for a while, so the app stays small and a crash in the library cannot end a recording.
//!
//! Protocol: the app writes one JSON line `{"samples":N,"language":"es"}` followed by N 16-bit
//! samples (16 kHz mono); the helper answers with one JSON line.

use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The helper gives the memory back after this long without speech; the next chunk starts it again.
const IDLE_EXIT: Duration = Duration::from_secs(60);

/// What the helper says once the model is loaded.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Ready {
    pub load_ms: u64,
    /// Where the model runs: "cpu" or a graphics backend such as "vulkan".
    pub backend: String,
    #[serde(default)]
    pub error: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Answer {
    pub text: String,
    pub ms: u64,
    #[serde(default)]
    pub error: String,
}

#[derive(Serialize, Deserialize)]
struct Request {
    samples: usize,
    language: String,
}

/// Start this program again as a helper that runs one model. It ends when the app does.
pub fn spawn_helper(mode: &str, model: &Path, extra: &[&str]) -> Result<(Child, ChildStdin, BufReader<ChildStdout>)> {
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.arg(mode).arg(model).args(extra);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn()?;
    #[cfg(target_os = "windows")]
    super::kill_with_parent(&child);
    let stdin = child.stdin.take().ok_or_else(|| anyhow!("no helper input"))?;
    let stdout = BufReader::new(child.stdout.take().ok_or_else(|| anyhow!("no helper output"))?);
    Ok((child, stdin, stdout))
}

/// A running helper with its model loaded.
pub struct Worker {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    pub ready: Ready,
}

impl Worker {
    pub fn start(model: &Path, use_gpu: bool) -> Result<Self> {
        let (child, stdin, stdout) = spawn_helper("--speech-worker", model, &[if use_gpu { "gpu" } else { "cpu" }])?;
        let mut worker = Self { child, stdin, stdout, ready: Ready::default() };
        worker.ready = worker.read_line()?;
        if !worker.ready.error.is_empty() {
            bail!("{}", worker.ready.error);
        }
        Ok(worker)
    }

    pub fn peak_memory_mb(&self) -> u64 {
        peak_memory_mb(&self.child)
    }

    fn read_line<T: serde::de::DeserializeOwned>(&mut self) -> Result<T> {
        let mut line = String::new();
        if self.stdout.read_line(&mut line)? == 0 {
            bail!("the speech engine stopped");
        }
        Ok(serde_json::from_str(&line)?)
    }

    /// `language` is a code such as "es", or empty to let the model detect it.
    pub fn transcribe(&mut self, pcm: &[i16], language: &str) -> Result<Answer> {
        let request = Request { samples: pcm.len(), language: language.to_string() };
        writeln!(self.stdin, "{}", serde_json::to_string(&request)?)?;
        let bytes: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
        self.stdin.write_all(&bytes)?;
        self.stdin.flush()?;
        self.read_line()
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The helper used for meetings, with the model and device it was started for.
static SHARED: Mutex<Option<(std::path::PathBuf, bool, Worker)>> = Mutex::new(None);

/// End the shared helper now instead of when it goes idle.
pub fn stop() {
    *SHARED.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Transcribe one chunk with the shared helper, starting it if it is not running or has gone idle.
pub fn transcribe(model: &Path, use_gpu: bool, pcm: &[i16], language: &str) -> Result<String> {
    let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());

    if let Some((path, gpu, worker)) = shared.as_mut() {
        if path == model && *gpu == use_gpu {
            if let Ok(answer) = worker.transcribe(pcm, language) {
                return answer_text(answer);
            }
        }
        *shared = None; // idle, crashed, or another model
    }
    let mut worker = Worker::start(model, use_gpu)?;
    let answer = worker.transcribe(pcm, language)?;
    *shared = Some((model.to_path_buf(), use_gpu, worker));
    answer_text(answer)
}

fn answer_text(answer: Answer) -> Result<String> {
    if answer.error.is_empty() {
        Ok(answer.text)
    } else {
        Err(anyhow!("{}", answer.error))
    }
}

/// Entry point of the helper process.
pub fn run_worker(args: &[String]) -> Result<()> {
    let mut out = std::io::stdout();
    let mut say = |line: String| -> Result<()> {
        writeln!(out, "{line}")?;
        Ok(out.flush()?)
    };
    let started = Instant::now();
    let (model, use_gpu) = match args {
        [model, device, ..] => (model, device == "gpu"),
        _ => bail!("usage: --speech-worker <model.gguf> <cpu|gpu>"),
    };
    let mut session = match library::Session::open(Path::new(model), use_gpu) {
        Ok(s) => s,
        Err(e) => return say(serde_json::to_string(&Ready { error: e.to_string(), ..Default::default() })?),
    };
    say(serde_json::to_string(&Ready {
        load_ms: started.elapsed().as_millis() as u64,
        backend: session.backend(),
        error: String::new(),
    })?)?;

    // Requests are read on their own thread so that waiting for one can time out.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut input = BufReader::new(std::io::stdin());
        let mut line = String::new();
        while input.read_line(&mut line).is_ok_and(|n| n > 0) {
            let Ok(request) = serde_json::from_str::<Request>(&line) else { return };
            let mut bytes = vec![0u8; request.samples * 2];
            if input.read_exact(&mut bytes).is_err() {
                return;
            }
            let pcm: Vec<f32> =
                bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
            if tx.send((pcm, request.language)).is_err() {
                return;
            }
            line.clear();
        }
    });
    while let Ok((pcm, language)) = rx.recv_timeout(IDLE_EXIT) {
        let t0 = Instant::now();
        let mut answer = Answer::default();
        match session.run(&pcm, &language) {
            Ok(text) => answer.text = text,
            Err(e) => answer.error = e.to_string(),
        }
        answer.ms = t0.elapsed().as_millis() as u64;
        say(serde_json::to_string(&answer)?)?;
    }
    Ok(())
}

/// Most memory a process has had in use at once, model file included, in MB.
pub fn peak_memory_mb(#[allow(unused)] child: &Child) -> u64 {
    #[cfg(target_os = "windows")]
    unsafe {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        let size = std::mem::size_of_val(&counters) as u32;
        if GetProcessMemoryInfo(child.as_raw_handle() as _, &mut counters, size) != 0 {
            return counters.PeakWorkingSetSize as u64 / (1024 * 1024);
        }
    }
    0
}

pub use library::{VoiceModel, VoiceSession};

/// The parts of `transcribe.h` (version 0.6) that Waffle uses.
#[cfg(target_os = "windows")]
mod library {
    use crate::speakers::{Turn, Voices};
    use anyhow::{anyhow, bail, Result};
    use std::ffi::{c_char, c_int, c_void, CStr, CString};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows_sys::Win32::Foundation::HMODULE;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH};

    const VERSION: &str = "0.6.0"; // the structs below match this version only
    const BACKEND_CPU: c_int = 1;
    const BACKEND_VULKAN: c_int = 3;
    const UNSUPPORTED_LANGUAGE: c_int = 10;
    const OUTPUT_TRUNCATED: c_int = 18;
    const OUTPUT_REPETITION: c_int = 19;
    const INPUT_TOO_SHORT: c_int = 21;

    #[repr(C)]
    struct LoadParams {
        struct_size: u64,
        backend: c_int,
        device: *mut c_void,
        no_mmap: bool,
        metadata_only: bool,
    }

    #[repr(C)]
    struct SessionParams {
        struct_size: u64,
        n_threads: c_int,
        kv_type: c_int,
        n_ctx: i32,
    }

    #[repr(C)]
    struct RunParams {
        struct_size: u64,
        task: c_int,
        timestamps: c_int,
        pnc: c_int,
        itn: c_int,
        diarize: c_int,
        language: *const c_char,
        target_language: *const c_char,
        keep_special_tags: bool,
        family: *const c_void,
        spec_k_drafts: i32,
        vocabulary: *const *const c_char,
        n_vocabulary: i32,
        prompt: *const c_char,
        prefix: *const c_char,
        transcript_style: c_int,
    }

    struct Api {
        run_params_init: unsafe extern "C" fn(*mut RunParams),
        run: unsafe extern "C" fn(*mut c_void, *const f32, c_int, *const RunParams) -> c_int,
        full_text: unsafe extern "C" fn(*const c_void) -> *const c_char,
        status: unsafe extern "C" fn(c_int) -> *const c_char,
        backend: unsafe extern "C" fn(*const c_void) -> *const c_char,
        get_model: unsafe extern "C" fn(*const c_void) -> *const c_void,
    }

    /// Lives as long as the helper process, so nothing is freed by hand.
    pub struct Session {
        api: Api,
        handle: *mut c_void,
    }

    unsafe fn text(ptr: *const c_char) -> String {
        if ptr.is_null() {
            String::new()
        } else {
            CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    }

    // Every use names the exact C signature it converts to.
    macro_rules! function {
        ($lib:expr, $name:literal, $signature:ty) => {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, $signature>(
                GetProcAddress($lib, concat!($name, "\0").as_ptr())
                    .ok_or_else(|| anyhow!("the speech engine has no {}", $name))?,
            )
        };
    }

    type StatusText = unsafe extern "C" fn(c_int) -> *const c_char;

    unsafe fn check(status: StatusText, code: c_int) -> Result<()> {
        if code == 0 { Ok(()) } else { Err(anyhow!("{}", text(status(code)))) }
    }

    /// Load the engine and check that it is the version the structs were written for.
    unsafe fn load_engine() -> Result<(HMODULE, StatusText)> {
            let dll = crate::plugins::find_speech_engine()
                .ok_or_else(|| anyhow!("the speech engine is not installed; set it up in Settings → Speech"))?;
            let folder = dll.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let wide: Vec<u16> = dll.as_os_str().encode_wide().chain([0]).collect();
            let lib = LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH);
            if lib.is_null() {
                bail!("Windows could not load the speech engine: {}", std::io::Error::last_os_error());
            }
            let version = function!(lib, "transcribe_version", unsafe extern "C" fn() -> *const c_char);
            let found = text(version());
            if found != VERSION {
                bail!("the speech engine is version {found}, but Waffle needs {VERSION}; install it again");
            }
            let status = function!(lib, "transcribe_status_string", StatusText);
            let init = function!(lib, "transcribe_init_backends", unsafe extern "C" fn(*const c_char) -> c_int);
            check(status, init(CString::new(folder)?.as_ptr()))?;
            Ok((lib, status))
    }

    impl Session {
        pub fn open(model: &Path, use_gpu: bool) -> Result<Self> {
            unsafe {
                let (lib, status) = load_engine()?;
                let load_params_init = function!(lib, "transcribe_model_load_params_init", unsafe extern "C" fn(*mut LoadParams));
                let session_params_init = function!(lib, "transcribe_session_params_init", unsafe extern "C" fn(*mut SessionParams));
                let mut load: LoadParams = std::mem::zeroed();
                load_params_init(&mut load);
                load.backend = if use_gpu { BACKEND_VULKAN } else { BACKEND_CPU };
                let mut params: SessionParams = std::mem::zeroed();
                session_params_init(&mut params);
                params.n_threads = super::super::speech_threads() as c_int;

                let open = function!(
                    lib,
                    "transcribe_open",
                    unsafe extern "C" fn(*const c_char, *const LoadParams, *const SessionParams, *mut *mut c_void) -> c_int
                );
                let path = CString::new(model.to_string_lossy().as_bytes())?;
                let mut handle = std::ptr::null_mut();
                check(status, open(path.as_ptr(), &load, &params, &mut handle))?;
                Ok(Self {
                    api: Api {
                        run_params_init: function!(lib, "transcribe_run_params_init", unsafe extern "C" fn(*mut RunParams)),
                        run: function!(
                            lib,
                            "transcribe_run",
                            unsafe extern "C" fn(*mut c_void, *const f32, c_int, *const RunParams) -> c_int
                        ),
                        full_text: function!(lib, "transcribe_full_text", unsafe extern "C" fn(*const c_void) -> *const c_char),
                        backend: function!(lib, "transcribe_model_backend", unsafe extern "C" fn(*const c_void) -> *const c_char),
                        get_model: function!(lib, "transcribe_get_model", unsafe extern "C" fn(*const c_void) -> *const c_void),
                        status,
                    },
                    handle,
                })
            }
        }

        pub fn backend(&self) -> String {
            unsafe { text((self.api.backend)((self.api.get_model)(self.handle))) }
        }

        pub fn run(&mut self, pcm: &[f32], language: &str) -> Result<String> {
            let language = CString::new(language)?;
            unsafe {
                let mut params: RunParams = std::mem::zeroed();
                (self.api.run_params_init)(&mut params);
                if !language.is_empty() {
                    params.language = language.as_ptr();
                }
                let mut code = (self.api.run)(self.handle, pcm.as_ptr(), pcm.len() as c_int, &params);
                if code == UNSUPPORTED_LANGUAGE {
                    params.language = std::ptr::null(); // let the model decide instead of losing the words
                    code = (self.api.run)(self.handle, pcm.as_ptr(), pcm.len() as c_int, &params);
                }
                match code {
                    // The last two still leave the text written so far.
                    0 | OUTPUT_TRUNCATED | OUTPUT_REPETITION => Ok(text((self.api.full_text)(self.handle))),
                    INPUT_TOO_SHORT => Ok(String::new()),
                    code => Err(anyhow!("{}", text((self.api.status)(code)))),
                }
            }
        }
    }

    // ---- Who spoke when: the parts of `transcribe/diarize.h` that Waffle uses. ----

    #[repr(C)]
    struct VoiceParams {
        struct_size: u64,
        n_threads: i32,
    }

    #[repr(C)]
    struct VoiceOptions {
        struct_size: u64,
        family: *const c_void,
    }

    /// Options of the Nemotron model: how long it waits before it says who is speaking.
    #[repr(C)]
    struct VoiceDelay {
        size: u64,
        kind: u32,
        _gap: u32, // the first two fields are a struct of their own in C, padded to 16 bytes
        preset: c_int,
    }

    /// One second, for names while people speak. The usual setting is the model's own, 30 seconds: the
    /// most accurate and by far the cheapest.
    const DELAY_SHORT: c_int = 2;

    #[repr(C)]
    struct VoiceProgress {
        struct_size: u64,
        processed_ms: i64,
        n_segments: i32,
    }

    #[repr(C)]
    struct VoiceSegment {
        struct_size: u64,
        t0_ms: i64,
        t1_ms: i64,
        speaker_id: i32,
        p: f32,
    }

    #[derive(Clone, Copy)]
    struct VoiceApi {
        params_init: unsafe extern "C" fn(*mut VoiceParams),
        session_init: unsafe extern "C" fn(*mut c_void, *const VoiceParams, *mut *mut c_void) -> c_int,
        options_init: unsafe extern "C" fn(*mut VoiceOptions),
        delay_init: unsafe extern "C" fn(*mut VoiceDelay),
        begin: unsafe extern "C" fn(*mut c_void, *const VoiceOptions) -> c_int,
        feed: unsafe extern "C" fn(*mut c_void, *const f32, c_int) -> c_int,
        flush: unsafe extern "C" fn(*mut c_void) -> c_int,
        progress_init: unsafe extern "C" fn(*mut VoiceProgress),
        progress: unsafe extern "C" fn(*const c_void, *mut VoiceProgress) -> c_int,
        segment_init: unsafe extern "C" fn(*mut VoiceSegment),
        segment: unsafe extern "C" fn(*const c_void, c_int, *mut VoiceSegment) -> c_int,
        status: StatusText,
    }

    /// The model that tells voices apart. Like `Session`, it lives as long as the helper process.
    pub struct VoiceModel {
        api: VoiceApi,
        handle: *mut c_void,
        quick: bool,
    }

    /// One recording, or one channel of it, being listened to.
    pub struct VoiceSession {
        api: VoiceApi,
        handle: *mut c_void,
    }

    impl VoiceModel {
        /// `quick` names people within a second. It costs forty times more, so it runs on the graphics
        /// chip when there is one.
        pub fn load(model: &Path, quick: bool) -> Result<Self> {
            unsafe {
                let (lib, status) = load_engine()?;
                let init = function!(lib, "transcribe_model_load_params_init", unsafe extern "C" fn(*mut LoadParams));
                let mut params: LoadParams = std::mem::zeroed();
                init(&mut params);
                params.backend = if quick { BACKEND_VULKAN } else { BACKEND_CPU };
                let load = function!(
                    lib,
                    "transcribe_model_load_file",
                    unsafe extern "C" fn(*const c_char, *const LoadParams, *mut *mut c_void) -> c_int
                );
                let path = CString::new(model.to_string_lossy().as_bytes())?;
                let mut handle = std::ptr::null_mut();
                let mut code = load(path.as_ptr(), &params, &mut handle);
                if code != 0 && quick {
                    params.backend = BACKEND_CPU;
                    code = load(path.as_ptr(), &params, &mut handle);
                }
                check(status, code)?;
                let api = VoiceApi {
                    params_init: function!(lib, "transcribe_diarize_session_params_init", unsafe extern "C" fn(*mut VoiceParams)),
                    session_init: function!(
                        lib,
                        "transcribe_diarize_session_init",
                        unsafe extern "C" fn(*mut c_void, *const VoiceParams, *mut *mut c_void) -> c_int
                    ),
                    options_init: function!(lib, "transcribe_diarize_params_init", unsafe extern "C" fn(*mut VoiceOptions)),
                    delay_init: function!(
                        lib,
                        "transcribe_nemotron3_diar_diarize_ext_init",
                        unsafe extern "C" fn(*mut VoiceDelay)
                    ),
                    begin: function!(
                        lib,
                        "transcribe_diarize_stream_begin",
                        unsafe extern "C" fn(*mut c_void, *const VoiceOptions) -> c_int
                    ),
                    feed: function!(
                        lib,
                        "transcribe_diarize_stream_feed",
                        unsafe extern "C" fn(*mut c_void, *const f32, c_int) -> c_int
                    ),
                    flush: function!(lib, "transcribe_diarize_stream_flush", unsafe extern "C" fn(*mut c_void) -> c_int),
                    progress_init: function!(lib, "transcribe_diarize_result_init", unsafe extern "C" fn(*mut VoiceProgress)),
                    progress: function!(
                        lib,
                        "transcribe_diarize_get_result",
                        unsafe extern "C" fn(*const c_void, *mut VoiceProgress) -> c_int
                    ),
                    segment_init: function!(lib, "transcribe_speaker_segment_init", unsafe extern "C" fn(*mut VoiceSegment)),
                    segment: function!(
                        lib,
                        "transcribe_diarize_get_segment",
                        unsafe extern "C" fn(*const c_void, c_int, *mut VoiceSegment) -> c_int
                    ),
                    status,
                };
                Ok(Self { api, handle, quick })
            }
        }

        pub fn begin(&self) -> Result<VoiceSession> {
            unsafe {
                let mut params: VoiceParams = std::mem::zeroed();
                (self.api.params_init)(&mut params);
                params.n_threads = super::super::speech_threads().min(4) as i32;
                let mut handle = std::ptr::null_mut();
                check(self.api.status, (self.api.session_init)(self.handle, &params, &mut handle))?;
                let mut delay: VoiceDelay = std::mem::zeroed();
                (self.api.delay_init)(&mut delay);
                if self.quick {
                    delay.preset = DELAY_SHORT;
                }
                let mut options: VoiceOptions = std::mem::zeroed();
                (self.api.options_init)(&mut options);
                options.family = &delay as *const _ as *const c_void;
                check(self.api.status, (self.api.begin)(handle, &options))?;
                Ok(VoiceSession { api: self.api, handle })
            }
        }
    }

    impl VoiceSession {
        /// Listen to more audio and return every turn so far. `end` settles the last ones.
        pub fn feed(&mut self, pcm: &[f32], end: bool) -> Result<Voices> {
            unsafe {
                let api = &self.api;
                check(api.status, (api.feed)(self.handle, pcm.as_ptr(), pcm.len() as c_int))?;
                if end {
                    check(api.status, (api.flush)(self.handle))?;
                }
                let mut progress: VoiceProgress = std::mem::zeroed();
                (api.progress_init)(&mut progress);
                check(api.status, (api.progress)(self.handle, &mut progress))?;
                let mut voices = Voices { done_ms: progress.processed_ms as u64, ..Default::default() };
                for i in 0..progress.n_segments {
                    let mut s: VoiceSegment = std::mem::zeroed();
                    (api.segment_init)(&mut s);
                    check(api.status, (api.segment)(self.handle, i, &mut s))?;
                    voices.turns.push(Turn { start_ms: s.t0_ms as u64, end_ms: s.t1_ms as u64, voice: s.speaker_id as u32 });
                }
                voices.turns.sort_by_key(|t| t.start_ms);
                Ok(voices)
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod library {
    pub struct Session;
    impl Session {
        pub fn open(_: &std::path::Path, _: bool) -> anyhow::Result<Self> {
            anyhow::bail!("local speech models need Windows")
        }
        pub fn backend(&self) -> String {
            String::new()
        }
        pub fn run(&mut self, _: &[f32], _: &str) -> anyhow::Result<String> {
            anyhow::bail!("local speech models need Windows")
        }
    }
    pub struct VoiceModel;
    pub struct VoiceSession;
    impl VoiceModel {
        pub fn load(_: &std::path::Path, _: bool) -> anyhow::Result<Self> {
            anyhow::bail!("local speech models need Windows")
        }
        pub fn begin(&self) -> anyhow::Result<VoiceSession> {
            anyhow::bail!("local speech models need Windows")
        }
    }
    impl VoiceSession {
        pub fn feed(&mut self, _: &[f32], _: bool) -> anyhow::Result<crate::speakers::Voices> {
            anyhow::bail!("local speech models need Windows")
        }
    }
}
