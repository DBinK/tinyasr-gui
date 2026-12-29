//! tinyasr 麦克风测试的 Rust 侧。
//!
//! 线程分工：
//! - 采集线程（cpal）：系统麦克风 → 单声道 float 缓冲（设备采样率）
//! - UI 线程（NSH 引擎）：轮询取缓冲、重采样到 16 kHz，经 channel 发给 worker
//! - worker 线程：本地拥有 `Arc<Models>`，在其内借用创建 tinyasr `Session`
//!   （或攒整段音频），处理 Audio/Poll/Stop 命令并回传文本。
//!   Session 是 !Send 的（Options 带 Box<dyn Fn> 时钟），从不跨线程传递。
//!
//! 模型从应用同级 `tinyasr/` 目录懒加载并按文件名缓存（zh.tzf / yue.tzf +
//! silero_vad.onnx，需先解压 .gz）。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use nsh_core::prelude::*;
use tinyasr::{Event, Models, Options, Session, Transcription, Word};

/// What the nshm exports to TSX, imported from `tinyasr-gui-native`.
#[native_module("tinyasr-gui-native")]
fn native(registry: &mut Registry) {
    registry.module::<Asr>();
}

// ---------- 模型缓存与路径 ----------

static MODEL_CACHE: LazyLock<Mutex<HashMap<String, Arc<Models>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// lang 码 → 模型文件名：yue 用粤语模型，其余（zh-Hans/zh-Hant/zh）用中文模型。
fn model_file(lang: &str) -> &'static str {
    if lang.eq_ignore_ascii_case("yue") {
        "yue.tzf"
    } else {
        "zh.tzf"
    }
}

/// 目录是否可作模型目录：必须有 VAD，且至少含一种语言模型（单语言包只含其一）。
fn has_models(dir: &PathBuf) -> bool {
    dir.join("silero_vad.onnx").is_file()
        && (dir.join("zh.tzf").is_file() || dir.join("yue.tzf").is_file())
}

/// 找模型目录，优先级：环境变量 TINYASR_MODELS_DIR → exe 同级 models/（分发包布局）
/// → macOS .app 的 Contents/Resources/models/ → 当前目录附近的 models/（开发布局）。
fn models_dir() -> Result<PathBuf, String> {
    if let Ok(dir) = std::env::var("TINYASR_MODELS_DIR") {
        return Ok(PathBuf::from(dir));
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("models"));
            candidates.push(dir.join("../Resources/models"));
            candidates.push(dir.join("../models"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("../models"));
        candidates.push(cwd.join("models"));
        candidates.push(cwd.join("../../models"));
    }
    let mut tried = Vec::new();
    for cand in candidates {
        tried.push(cand.display().to_string());
        if has_models(&cand) {
            return Ok(cand);
        }
    }
    Err(format!(
        "找不到模型目录（已解压的 zh.tzf/yue.tzf/silero_vad.onnx），试过: {}。\
         先运行 scripts/download-models.ps1 或 scripts/download-models.sh 下载到 models/，\
         或设环境变量 TINYASR_MODELS_DIR 指向模型目录。",
        tried.join(", ")
    ))
}

/// 加载（或取缓存的）模型，按文件名缓存一个 Arc，整个进程复用。
fn load_model(lang: &str) -> Result<Arc<Models>, String> {
    let file = model_file(lang);
    if let Some(m) = MODEL_CACHE.lock().unwrap().get(file) {
        return Ok(m.clone());
    }
    let dir = models_dir()?;
    let models = Models::load_file(dir.join(file), dir.join("silero_vad.onnx"))
        .map_err(|e| format!("加载 {} 失败: {e}", dir.join(file).display()))?;
    let models = Arc::new(models);
    MODEL_CACHE.lock().unwrap().insert(file.to_string(), models.clone());
    Ok(models)
}

// ---------- worker 线程：本地拥有 Models 与 Session ----------

enum Cmd {
    Start {
        models: Arc<Models>,
        live: bool,
        lang: String,
        ready: Sender<Result<String, String>>,
    },
    Audio(Vec<f32>),
    Poll(Sender<(String, String)>),
    Stop(Sender<Result<String, String>>),
}

fn append_words(dst: &mut String, words: &[Word]) {
    for w in words {
        if !w.join && !dst.is_empty() && !dst.ends_with([' ', '\n']) {
            dst.push(' ');
        }
        dst.push_str(&w.text);
    }
}

fn fold_events(events: Vec<Event>, committed: &mut String, partial: &mut String) {
    for ev in events {
        match ev {
            Event::Commit(words) => {
                append_words(committed, &words);
                partial.clear();
            }
            Event::Replace(words) => {
                committed.clear();
                append_words(committed, &words);
                partial.clear();
            }
            Event::Partial { open, tail } => {
                let mut text = String::new();
                append_words(&mut text, &open);
                append_words(&mut text, &tail);
                *partial = text;
            }
            Event::Eou { .. } => {}
        }
    }
}

/// 一次录音会话（在 worker 线程上跑完）：Session 在此借用本地 models，
/// 构造、使用、drop 全程不离开本线程。Stop 后返回定稿文本并回到待命。
fn run_session(
    models: Arc<Models>,
    live: bool,
    lang: &str,
    rx: &Receiver<Cmd>,
    ready: Sender<Result<String, String>>,
) {
    let mut session = None;
    if live {
        match Session::new(&models, lang, Options::default()) {
            Ok(s) => session = Some(s),
            Err(e) => {
                let _ = ready.send(Err(format!("语言 {lang} 不可用: {e}")));
                return;
            }
        }
    }
    let resolved = session
        .as_ref()
        .map(|s| s.lang().to_string())
        .unwrap_or_else(|| lang.to_string());
    let _ = ready.send(Ok(resolved));

    let mut committed = String::new();
    let mut partial = String::new();
    let mut file_pcm: Vec<f32> = Vec::new();
    loop {
        let cmd = match rx.recv() {
            Ok(c) => c,
            Err(_) => return, // UI 侧全部 Sender 已 drop，退出
        };
        match cmd {
            Cmd::Audio(pcm) => {
                if let Some(s) = session.as_mut() {
                    let events = s.push(&pcm);
                    fold_events(events, &mut committed, &mut partial);
                } else {
                    file_pcm.extend_from_slice(&pcm);
                }
            }
            Cmd::Poll(reply) => {
                let _ = reply.send((committed.clone(), partial.clone()));
            }
            Cmd::Stop(reply) => {
                let text = if let Some(mut s) = session.take() {
                    let events = s.finish();
                    fold_events(events, &mut committed, &mut partial);
                    partial.clear();
                    committed.clone()
                } else {
                    match Transcription::new(&models, lang, 4) {
                        Ok(mut t) => {
                            t.push(&file_pcm);
                            t.finish();
                            let mut text = String::new();
                            for words in t {
                                append_words(&mut text, &words);
                            }
                            text
                        }
                        Err(e) => {
                            let _ = reply.send(Err(format!("语言 {lang} 不可用: {e}")));
                            return;
                        }
                    }
                };
                let _ = reply.send(Ok(text));
                return;
            }
            Cmd::Start { ready, .. } => {
                let _ = ready.send(Err("上一会话尚未停止".to_string()));
            }
        }
    }
}

fn worker_loop(rx: Receiver<Cmd>) {
    loop {
        let cmd = match rx.recv() {
            Ok(c) => c,
            Err(_) => return,
        };
        match cmd {
            Cmd::Start {
                models,
                live,
                lang,
                ready,
            } => run_session(models, live, &lang, &rx, ready),
            Cmd::Audio(_) => {}
            Cmd::Poll(reply) => {
                let _ = reply.send((String::new(), String::new()));
            }
            Cmd::Stop(reply) => {
                let _ = reply.send(Err("没有在录音".to_string()));
            }
        }
    }
}

// ---------- UI 侧状态（全部 Send：channel + 采集句柄 + 镜像文本） ----------

/// 录音快照，TSX 每 200ms 轮询一次显示。
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Snapshot {
    /// 是否正在录音。
    pub recording: bool,
    /// 最近一窗的电平（RMS ×4，clamp 0..1），给电平条用。
    pub level: f32,
    /// 已录秒数。
    pub seconds: f32,
    /// 已定稿文本（实时模式下随时增长）。
    pub committed: String,
    /// 当前未定稿文本（仅实时模式）。
    pub partial: String,
}

struct Capture {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    buffer: Arc<Mutex<Vec<f32>>>,
    rate: u32,
}

struct Inner {
    capture: Option<Capture>,
    worker_tx: Option<Sender<Cmd>>,
    worker_handle: Option<JoinHandle<()>>,
    committed: String,
    partial: String,
    seconds: f32,
    level: f32,
    /// 重采样读取位置（在 pending 中的小数下标）。
    pos: f64,
    pending: Vec<f32>,
}

impl Default for Inner {
    fn default() -> Self {
        Inner {
            capture: None,
            worker_tx: None,
            worker_handle: None,
            committed: String::new(),
            partial: String::new(),
            seconds: 0.0,
            level: 0.0,
            pos: 0.0,
            pending: Vec::new(),
        }
    }
}

static STATE: LazyLock<Mutex<Inner>> = LazyLock::new(|| Mutex::new(Inner::default()));

/// 把设备采样率的单声道样本线性重采样到 16 kHz，跨轮询保留小数相位与尾部。
fn resample_16k(inner: &mut Inner, input: Vec<f32>, rate: u32) -> Vec<f32> {
    if rate == 16_000 {
        inner.seconds += input.len() as f32 / 16_000.0;
        return input;
    }
    inner.pending.extend_from_slice(&input);
    let step = rate as f64 / 16_000.0;
    let mut out = Vec::with_capacity((inner.pending.len() as f64 / step) as usize + 1);
    let mut pos = inner.pos;
    while (pos as usize) + 1 < inner.pending.len() {
        let i = pos as usize;
        let frac = pos - i as f64;
        let a = inner.pending[i] as f64;
        let b = inner.pending[i + 1] as f64;
        out.push((a + (b - a) * frac) as f32);
        pos += step;
    }
    // pos 在最后一步后可越过 pending 尾部（<= step-1），consumed 截断到实际长度，
    // 剩余小数相位留待下一窗从新样本开头续算。
    let consumed = (pos as usize).min(inner.pending.len());
    inner.pending.drain(..consumed);
    inner.pos = pos - consumed as f64;
    inner.seconds += out.len() as f32 / 16_000.0;
    out
}

fn rms_scale(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mean_sq = samples.iter().map(|s| (*s as f64) * (*s as f64)).sum::<f64>() / samples.len() as f64;
    (mean_sq.sqrt() as f32 * 4.0).clamp(0.0, 1.0)
}

// ---------- 麦克风采集线程 ----------

trait ToF32: Copy {
    fn to_f32(self) -> f32;
}
impl ToF32 for f32 {
    fn to_f32(self) -> f32 {
        self
    }
}
impl ToF32 for f64 {
    fn to_f32(self) -> f32 {
        self as f32
    }
}
impl ToF32 for i16 {
    fn to_f32(self) -> f32 {
        self as f32 / 32768.0
    }
}
impl ToF32 for i32 {
    fn to_f32(self) -> f32 {
        self as f32 / 2147483648.0
    }
}
impl ToF32 for u16 {
    fn to_f32(self) -> f32 {
        (self as f32 - 32768.0) / 32768.0
    }
}
impl ToF32 for u32 {
    fn to_f32(self) -> f32 {
        (self as f64 - 2147483648.0) as f32 / 2147483648.0
    }
}

fn build_stream<T: cpal::SizedSample + ToF32 + Send + 'static>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    buffer: Arc<Mutex<Vec<f32>>>,
) -> Result<cpal::Stream, String> {
    use cpal::traits::DeviceTrait;
    let channels = config.channels.max(1) as usize;
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                let mut mono: Vec<f32> = Vec::with_capacity(data.len() / channels + 1);
                for frame in data.chunks_exact(channels) {
                    let sum: f32 = frame.iter().map(|s| s.to_f32()).sum();
                    mono.push(sum / channels as f32);
                }
                if let Ok(mut b) = buffer.lock() {
                    b.extend_from_slice(&mono);
                }
            },
            |err| eprintln!("音频流错误: {err}"),
            None,
        )
        .map_err(|e| format!("打开麦克风失败: {e}"))
}

fn run_capture(
    stop: Arc<AtomicBool>,
    buffer: Arc<Mutex<Vec<f32>>>,
    ready: Sender<Result<u32, String>>,
) {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let fail = |msg: String| {
        let _ = ready.send(Err(msg));
    };
    let host = cpal::default_host();
    let Some(device) = host.default_input_device() else {
        fail("找不到默认麦克风输入设备，请检查系统音频设置".to_string());
        return;
    };
    let supported = match device.default_input_config() {
        Ok(c) => c,
        Err(e) => {
            fail(format!("读取默认输入配置失败: {e}"));
            return;
        }
    };
    let rate = supported.sample_rate().0;
    let config = supported.config();
    use cpal::SampleFormat;
    let stream = match supported.sample_format() {
        SampleFormat::F32 => build_stream::<f32>(&device, &config, buffer.clone()),
        SampleFormat::F64 => build_stream::<f64>(&device, &config, buffer.clone()),
        SampleFormat::I16 => build_stream::<i16>(&device, &config, buffer.clone()),
        SampleFormat::I32 => build_stream::<i32>(&device, &config, buffer.clone()),
        SampleFormat::U16 => build_stream::<u16>(&device, &config, buffer.clone()),
        SampleFormat::U32 => build_stream::<u32>(&device, &config, buffer.clone()),
        other => Err(format!("不支持的采样格式: {other:?}")),
    };
    let stream = match stream {
        Ok(s) => s,
        Err(e) => {
            fail(e);
            return;
        }
    };
    if let Err(e) = stream.play() {
        fail(format!("启动麦克风失败: {e}"));
        return;
    }
    let _ = ready.send(Ok(rate));
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn start_capture() -> Result<Capture, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let buffer = Arc::new(Mutex::new(Vec::new()));
    let (tx, rx) = channel::<Result<u32, String>>();
    let (stop2, buf2) = (stop.clone(), buffer.clone());
    let handle = std::thread::spawn(move || run_capture(stop2, buf2, tx));
    let rate = rx.recv().map_err(|_| "麦克风线程异常退出".to_string())??;
    Ok(Capture {
        stop,
        handle: Some(handle),
        buffer,
        rate,
    })
}

fn stop_capture(capture: &mut Capture) {
    capture.stop.store(true, Ordering::Relaxed);
    if let Some(h) = capture.handle.take() {
        let _ = h.join();
    }
}

/// 停止采集并排空剩余缓冲：停线程后取走全部未被 poll 取走的样本并重采样到 16 kHz，
/// 作为最后一窗音频在 Stop 之前发给 worker，句尾不因停止点丢字。
fn drain_capture_tail(inner: &mut Inner, mut capture: Capture) -> Vec<f32> {
    let rate = capture.rate;
    stop_capture(&mut capture);
    let leftover: Vec<f32> = {
        let mut b = capture.buffer.lock().unwrap();
        std::mem::take(&mut *b)
    };
    inner.level = rms_scale(&leftover);
    resample_16k(inner, leftover, rate)
}

// ---------- 导出给 TSX 的模块 ----------

/// 语音转文字测试模块：一个麦克风、一个会话（全局单实例）。
#[module]
pub struct Asr;

#[module]
impl Asr {
    /// 开始录音。mode="live" 实时转写（Session 流式出字），mode="file" 整段录完再转。
    /// lang 取 "zh-Hans" / "zh-Hant" / "yue"。首次使用某模型时会加载模型文件（约数秒）。
    /// 返回实际使用的语言码；失败以错误消息拒绝。
    pub async fn start(mode: String, lang: String) -> Result<String, String> {
        {
            let st = STATE.lock().unwrap();
            if st.capture.is_some() {
                return Err("正在录音中，请先停止".to_string());
            }
        }
        let lang_key = lang.clone();
        let loaded = blocking(move || load_model(&lang_key)).await;
        let models = match loaded {
            Ok(Ok(m)) => m,
            Ok(Err(e)) => return Err(e),
            Err(e) => return Err(format!("加载模型失败: {e}")),
        };
        // 确保 worker 线程在跑，拿到命令通道
        let tx = {
            let mut st = STATE.lock().unwrap();
            if st.worker_tx.is_none() {
                let (cmd_tx, cmd_rx) = channel::<Cmd>();
                let handle = std::thread::spawn(move || worker_loop(cmd_rx));
                st.worker_tx = Some(cmd_tx);
                st.worker_handle = Some(handle);
            }
            st.worker_tx.clone().unwrap()
        };
        let (ready_tx, ready_rx) = channel::<Result<String, String>>();
        tx.send(Cmd::Start {
            models,
            live: mode != "file",
            lang: lang.clone(),
            ready: ready_tx,
        })
        .map_err(|_| "识别 worker 已退出".to_string())?;
        let resolved = ready_rx.recv().map_err(|_| "识别 worker 无响应".to_string())??;
        let capture = match start_capture() {
            Ok(c) => c,
            Err(e) => {
                // worker 已建好会话：发 Stop 收尾，避免残留会话卡住下次 Start
                let (rtx, rrx) = channel::<Result<String, String>>();
                if tx.send(Cmd::Stop(rtx)).is_ok() {
                    let _ = rrx.recv();
                }
                return Err(e);
            }
        };
        let mut st = STATE.lock().unwrap();
        st.capture = Some(capture);
        st.committed.clear();
        st.partial.clear();
        st.seconds = 0.0;
        st.level = 0.0;
        st.pending.clear();
        st.pos = 0.0;
        Ok(resolved)
    }

    /// 轮询当前快照（电平、秒数、已定稿/未定稿文本）。每窗把新采到的音频喂给 worker。
    pub fn poll() -> Snapshot {
        let mut st = STATE.lock().unwrap();
        let Some(capture) = st.capture.as_ref() else {
            return Snapshot {
                recording: false,
                level: 0.0,
                seconds: st.seconds,
                committed: st.committed.clone(),
                partial: st.partial.clone(),
            };
        };
        let tx = st.worker_tx.clone();
        let rate = capture.rate;
        let fresh: Vec<f32> = {
            let mut b = capture.buffer.lock().unwrap();
            std::mem::take(&mut *b)
        };
        st.level = rms_scale(&fresh);
        let pcm16 = resample_16k(&mut st, fresh, rate);
        if let Some(tx) = tx {
            if !pcm16.is_empty() {
                let _ = tx.send(Cmd::Audio(pcm16));
            }
            let (reply_tx, reply_rx) = channel::<(String, String)>();
            if tx.send(Cmd::Poll(reply_tx)).is_ok() {
                if let Ok((committed, partial)) = reply_rx.recv() {
                    st.committed = committed;
                    st.partial = partial;
                }
            }
        }
        Snapshot {
            recording: true,
            level: st.level,
            seconds: st.seconds,
            committed: st.committed.clone(),
            partial: st.partial.clone(),
        }
    }

    /// 停止录音并定稿：live 模式返回流式最终文本，file 模式做整段第二遍转写后返回全文。
    pub async fn stop() -> Result<String, String> {
        let (capture, tx) = {
            let mut st = STATE.lock().unwrap();
            (st.capture.take(), st.worker_tx.clone())
        };
        let Some(tx) = tx else {
            return Err("没有在录音".to_string());
        };
        if let Some(cap) = capture {
            let tail = {
                let mut st = STATE.lock().unwrap();
                drain_capture_tail(&mut st, cap)
            };
            if !tail.is_empty() {
                let _ = tx.send(Cmd::Audio(tail));
            }
        }
        let stopped = blocking(move || -> Result<String, String> {
            let (reply_tx, reply_rx) = channel::<Result<String, String>>();
            tx.send(Cmd::Stop(reply_tx))
                .map_err(|_| "识别 worker 已退出".to_string())?;
            reply_rx.recv().map_err(|_| "识别 worker 无响应".to_string())?
        })
        .await;
        let text = match stopped {
            Ok(Ok(t)) => t,
            Ok(Err(e)) => return Err(e),
            Err(e) => return Err(format!("停止失败: {e}")),
        };
        let mut st = STATE.lock().unwrap();
        st.committed = text.clone();
        st.partial.clear();
        st.level = 0.0;
        Ok(text)
    }

    /// 可选语言码（界面选择器用；实际以所选模型的 langs 为准）。
    pub fn languages() -> Vec<String> {
        vec!["zh-Hans".to_string(), "zh-Hant".to_string(), "yue".to_string()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_chunk_boundaries_preserve_duration_and_pitch() {
        let mut inner = Inner::default();
        let src: Vec<f32> = (0..48_000)
            .map(|i| (2.0 * std::f64::consts::PI * 440.0 * i as f64 / 48_000.0).sin() as f32)
            .collect();
        let mut out = Vec::new();
        let mut at = 0usize;
        for size in [1usize, 7, 100, 999, 5000, 12345, 4000, 3000, 2000, 1000, 500, 100, 50, 7, 1] {
            if at >= src.len() {
                break;
            }
            let end = (at + size).min(src.len());
            out.extend(resample_16k(&mut inner, src[at..end].to_vec(), 48_000));
            at = end;
        }
        if at < src.len() {
            out.extend(resample_16k(&mut inner, src[at..].to_vec(), 48_000));
        }
        assert!((out.len() as i64 - 16_000).abs() <= 3, "len {}", out.len());
        let crossings = out.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!((420..=460).contains(&crossings), "crossings {crossings}");
    }

    #[test]
    fn drain_tail_returns_buffered_audio() {
        let capture = Capture {
            stop: Arc::new(AtomicBool::new(false)),
            handle: None,
            buffer: Arc::new(Mutex::new(vec![0.25; 4800])),
            rate: 48_000,
        };
        let mut inner = Inner::default();
        let tail = drain_capture_tail(&mut inner, capture);
        assert!((1595..=1600).contains(&tail.len()), "tail {}", tail.len());
        assert!(tail.iter().all(|s| (s - 0.25).abs() < 1e-6));
        assert!(inner.seconds > 0.09);
    }
}

#[cfg(test)]
mod model_dir_tests {
    use super::*;

    #[test]
    fn has_models_accepts_single_language_dirs() {
        let base = std::env::temp_dir().join(format!("ta-modeltest-{}", std::process::id()));
        let mk = |name: &str, files: &[&str]| {
            let d = base.join(name);
            std::fs::create_dir_all(&d).unwrap();
            for f in files {
                std::fs::write(d.join(f), b"x").unwrap();
            }
            d
        };
        assert!(has_models(&mk("zh", &["zh.tzf", "silero_vad.onnx"])));
        assert!(has_models(&mk("yue", &["yue.tzf", "silero_vad.onnx"])), "仅粤语包应被接受");
        assert!(!has_models(&mk("novad", &["zh.tzf"])));
        assert!(!has_models(&mk("empty", &[])));
        let _ = std::fs::remove_dir_all(&base);
    }
}
