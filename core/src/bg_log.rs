// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Reuse requires the attribution in NOTICE.md.

use std::any::Any;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const QUEUE_CAPACITY: usize = 1024;
const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
const MAX_MESSAGE_BYTES: usize = 16 * 1024;
const MAX_BATCH: usize = 64;
const FLUSH_INTERVAL: Duration = Duration::from_millis(250);
const DRAIN_TIMEOUT_MS: u64 = 500;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Level {
    Trace,
    Info,
    Warn,
    Error,
    Crash,
    Conflict,
    Quarantine,
    SelfTest,
}

impl Level {
    fn tag(self) -> &'static str {
        match self {
            Self::Trace => "TRACE",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
            Self::Crash => "CRASH",
            Self::Conflict => "CONFLICT",
            Self::Quarantine => "QUARANTINE",
            Self::SelfTest => "SELFTEST",
        }
    }

    fn urgent(self) -> bool {
        matches!(
            self,
            Self::Error | Self::Crash | Self::Conflict | Self::Quarantine
        )
    }
}

struct LogRecord {
    level: Level,
    subsystem: &'static str,
    message: String,
}

enum Message {
    Record(LogRecord),
    Stop,
}

static SENDER: OnceLock<SyncSender<Message>> = OnceLock::new();
static WRITER: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static STARTED: OnceLock<Instant> = OnceLock::new();
static DROPPED_COUNT: AtomicU64 = AtomicU64::new(0);
static TRACE_ENABLED: AtomicBool = AtomicBool::new(false);
static STOPPING: AtomicBool = AtomicBool::new(false);
static STOP_DEADLINE_MS: AtomicU64 = AtomicU64::new(u64::MAX);
static CRASH_PATH: OnceLock<PathBuf> = OnceLock::new();
static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();
static START_LOCK: Mutex<()> = Mutex::new(());

pub(crate) fn start(path: PathBuf, dev: bool) -> bool {
    let _start = START_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if SENDER.get().is_some() {
        return true;
    }

    let _ = STARTED.set(Instant::now());
    TRACE_ENABLED.store(dev, Ordering::Relaxed);
    if !STOPPING.load(Ordering::Acquire) {
        STOP_DEADLINE_MS.store(u64::MAX, Ordering::Release);
    }
    STOPPING.store(false, Ordering::Release);
    DROPPED_COUNT.store(0, Ordering::Relaxed);

    // Ensure the log directory exists before starting the writer thread so the
    // first write never fails silently on a missing folder.
    if let Some(parent) = path.parent() {
        if fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    let _ = LOG_PATH.set(path.clone());

    let previous = path.with_file_name("vidi-vice.prev.log");
    let crash = path.with_file_name("vidi-vice-crash.log");
    let crash_previous = path.with_file_name("vidi-vice-crash.prev.log");
    let _ = CRASH_PATH.set(crash.clone());
    let user_profile = std::env::var("USERPROFILE")
        .ok()
        .filter(|value| !value.is_empty());
    let (sender, receiver) = mpsc::sync_channel(QUEUE_CAPACITY);
    let writer = thread::Builder::new()
        .name("vidi-vice-logger".to_owned())
        .spawn(move || {
            writer_loop(
                receiver,
                path,
                previous,
                crash,
                crash_previous,
                user_profile,
            )
        });
    let Ok(writer) = writer else {
        return false;
    };

    if let Err(sender) = SENDER.set(sender) {
        drop(sender);
        let _ = writer.join();
        return false;
    }
    *WRITER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(writer);
    let _ = try_push(
        Level::Info,
        "logger",
        "background logger started".to_owned(),
    );
    true
}

pub(crate) fn try_push(level: Level, subsystem: &'static str, message: String) -> bool {
    if level == Level::Trace && !TRACE_ENABLED.load(Ordering::Relaxed) {
        return true;
    }
    if STOPPING.load(Ordering::Acquire) {
        return false;
    }
    let Some(sender) = SENDER.get() else {
        return false;
    };
    try_enqueue(
        sender,
        Message::Record(LogRecord {
            level,
            subsystem,
            message,
        }),
        &DROPPED_COUNT,
    )
}

fn try_enqueue(sender: &SyncSender<Message>, message: Message, dropped: &AtomicU64) -> bool {
    match sender.try_send(message) {
        Ok(()) => true,
        Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {
            dropped.fetch_add(1, Ordering::Relaxed);
            false
        }
    }
}

fn panic_message(
    context: &str,
    thread_name: &str,
    location: Option<&str>,
    payload: &(dyn Any + Send),
) -> String {
    let payload = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .unwrap_or("non-string panic payload");
    format!(
        "caught Rust panic; context={context}; thread={thread_name}; location={}; payload={payload}",
        location.unwrap_or("unknown")
    )
}

pub(crate) fn record_panic(
    context: &'static str,
    payload: &(dyn Any + Send),
    location: Option<&'static std::panic::Location<'static>>,
) -> bool {
    let current_thread = thread::current();
    let thread_name = current_thread.name().unwrap_or("unnamed");
    let location = location.map(|site| {
        let file = Path::new(site.file())
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("source");
        format!("{file}:{}:{}", site.line(), site.column())
    });
    let message = panic_message(context, thread_name, location.as_deref(), payload);
    if try_push(Level::Crash, "panic", message.clone()) {
        return true;
    }
    // Fallback: write directly to the crash log file so a panic is never
    // silently lost when the bounded channel is full or the logger is
    // already stopping.
    if let Some(path) = CRASH_PATH.get() {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let elapsed = elapsed_ms();
            let line = format!("[+{elapsed:06}ms] [CRASH] [panic] {message}");
            let _ = writeln!(f, "{line}");
            let _ = f.flush();
            return true;
        }
    }
    false
}

pub(crate) fn shutdown() {
    if STOPPING.load(Ordering::Acquire) {
        return;
    }
    let deadline = elapsed_ms().saturating_add(DRAIN_TIMEOUT_MS);
    STOP_DEADLINE_MS.store(deadline, Ordering::Release);
    if STOPPING.swap(true, Ordering::AcqRel) {
        return;
    }
    if let Some(sender) = SENDER.get() {
        let mut stop = Message::Stop;
        loop {
            match sender.try_send(stop) {
                Ok(()) => break,
                Err(mpsc::TrySendError::Full(returned)) => {
                    stop = returned;
                    if elapsed_ms() >= deadline {
                        break;
                    }
                    thread::sleep(Duration::from_millis(1));
                }
                Err(mpsc::TrySendError::Disconnected(_)) => break,
            }
        }
    }
    if let Some(writer) = WRITER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take()
    {
        let _ = writer.join();
    }
}

fn elapsed_ms() -> u64 {
    STARTED.get().map_or(0, |started| {
        started.elapsed().as_millis().min(u64::MAX as u128) as u64
    })
}

fn discard_queued(receiver: &Receiver<Message>) {
    loop {
        match receiver.try_recv() {
            Ok(Message::Record(_)) => {
                DROPPED_COUNT.fetch_add(1, Ordering::Relaxed);
            }
            Ok(Message::Stop) => {}
            Err(mpsc::TryRecvError::Empty | mpsc::TryRecvError::Disconnected) => return,
        }
    }
}

fn writer_loop(
    receiver: Receiver<Message>,
    log_path: PathBuf,
    log_previous: PathBuf,
    crash_path: PathBuf,
    crash_previous: PathBuf,
    user_profile: Option<String>,
) {
    let mut log = LogSink::new(log_path, log_previous, MAX_LOG_BYTES);
    let mut crash = LogSink::new(crash_path, crash_previous, MAX_LOG_BYTES);
    let mut pending = Vec::with_capacity(MAX_BATCH);
    let mut flush_deadline = Instant::now() + FLUSH_INTERVAL;

    loop {
        let now = Instant::now();
        if STOPPING.load(Ordering::Acquire)
            && elapsed_ms() >= STOP_DEADLINE_MS.load(Ordering::Acquire)
        {
            discard_queued(&receiver);
            flush_pending(&mut pending, &mut log, &mut crash, user_profile.as_deref());
            return;
        }
        let mut timeout = flush_deadline.saturating_duration_since(now);
        if STOPPING.load(Ordering::Acquire) {
            let remaining = STOP_DEADLINE_MS
                .load(Ordering::Acquire)
                .saturating_sub(elapsed_ms());
            timeout = timeout.min(Duration::from_millis(remaining));
        }
        if timeout.is_zero() {
            flush_pending(&mut pending, &mut log, &mut crash, user_profile.as_deref());
            flush_deadline = Instant::now() + FLUSH_INTERVAL;
            continue;
        }

        match receiver.recv_timeout(timeout) {
            Ok(Message::Record(record)) => {
                let urgent = record.level.urgent();
                pending.push(record);
                if urgent || pending.len() >= MAX_BATCH {
                    flush_pending(&mut pending, &mut log, &mut crash, user_profile.as_deref());
                    flush_deadline = Instant::now() + FLUSH_INTERVAL;
                }
            }
            Ok(Message::Stop) => {
                flush_pending(&mut pending, &mut log, &mut crash, user_profile.as_deref());
                return;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                flush_pending(&mut pending, &mut log, &mut crash, user_profile.as_deref());
                flush_deadline = Instant::now() + FLUSH_INTERVAL;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                flush_pending(&mut pending, &mut log, &mut crash, user_profile.as_deref());
                return;
            }
        }
    }
}

fn flush_pending(
    pending: &mut Vec<LogRecord>,
    log: &mut LogSink,
    crash: &mut LogSink,
    user_profile: Option<&str>,
) {
    let dropped = DROPPED_COUNT.swap(0, Ordering::Relaxed);
    if dropped > 0 {
        pending.push(LogRecord {
            level: Level::Warn,
            subsystem: "logger",
            message: format!("dropped {dropped} queued records because the bounded queue was full"),
        });
    }

    let elapsed = elapsed_ms();
    let mut crash_written = false;
    for record in pending.drain(..) {
        crash_written |= record.level == Level::Crash;
        let line = format_line(elapsed, &record, user_profile);
        let _ = log.append_line(line.as_bytes());
        if record.level == Level::Crash {
            let _ = crash.append_line(line.as_bytes());
        }
    }
    let _ = log.flush();
    if crash_written {
        let _ = crash.flush();
    }
}

fn format_line(elapsed_ms: u64, record: &LogRecord, user_profile: Option<&str>) -> String {
    let message = redact_and_flatten(&record.message, user_profile);
    let mut line = format!(
        "[+{elapsed_ms:06}ms] [{}] [{}] {message}",
        record.level.tag(),
        record.subsystem
    );
    line.push(char::from(10));
    line
}

fn redact_and_flatten(message: &str, user_profile: Option<&str>) -> String {
    let redacted = user_profile
        .filter(|profile| !profile.is_empty())
        .map_or_else(
            || message.to_owned(),
            |profile| message.replace(profile, "<USER>"),
        );
    let slash = char::from(92);
    let slash_r = format!("{slash}r");
    let slash_n = format!("{slash}n");
    let flattened = redacted
        .replace(char::from(13), &slash_r)
        .replace(char::from(10), &slash_n);
    truncate(&flattened)
}

fn truncate(message: &str) -> String {
    const SUFFIX: &str = " [truncated]";
    if message.len() <= MAX_MESSAGE_BYTES {
        return message.to_owned();
    }
    let mut end = MAX_MESSAGE_BYTES
        .saturating_sub(SUFFIX.len())
        .min(message.len());
    while !message.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{SUFFIX}", &message[..end])
}

struct LogSink {
    path: PathBuf,
    previous: PathBuf,
    max_bytes: u64,
    current_size: u64,
    writer: Option<BufWriter<File>>,
}

impl LogSink {
    fn new(path: PathBuf, previous: PathBuf, max_bytes: u64) -> Self {
        Self {
            path,
            previous,
            max_bytes,
            current_size: 0,
            writer: None,
        }
    }

    fn append_line(&mut self, line: &[u8]) -> io::Result<()> {
        self.ensure_open()?;
        if self.current_size > 0
            && self.current_size.saturating_add(line.len() as u64) > self.max_bytes
        {
            self.rotate()?;
            self.ensure_open()?;
        }
        let Some(writer) = self.writer.as_mut() else {
            return Err(io::Error::other("log writer did not open"));
        };
        writer.write_all(line)?;
        self.current_size = self.current_size.saturating_add(line.len() as u64);
        Ok(())
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Some(writer) = self.writer.as_mut() {
            writer.flush()?;
        }
        Ok(())
    }

    fn ensure_open(&mut self) -> io::Result<()> {
        if self.writer.is_some() {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        self.current_size = file.metadata()?.len();
        self.writer = Some(BufWriter::new(file));
        Ok(())
    }

    fn rotate(&mut self) -> io::Result<()> {
        if let Some(mut writer) = self.writer.take() {
            writer.flush()?;
        }
        match fs::remove_file(&self.previous) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        match fs::rename(&self.path, &self.previous) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        self.current_size = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "vidi-vice-log-test-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create test log directory");
        path
    }

    fn record(level: Level, message: &str) -> LogRecord {
        LogRecord {
            level,
            subsystem: "test",
            message: message.to_owned(),
        }
    }

    #[test]
    fn bounded_queue_drops_without_waiting_and_counts_records() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let dropped = AtomicU64::new(0);
        assert!(try_enqueue(
            &sender,
            Message::Record(record(Level::Info, "first")),
            &dropped
        ));
        let started = Instant::now();
        assert!(!try_enqueue(
            &sender,
            Message::Record(record(Level::Info, "second")),
            &dropped
        ));
        assert!(started.elapsed() < Duration::from_secs(1));
        assert_eq!(dropped.load(Ordering::Relaxed), 1);
        drop(receiver);
    }

    #[test]
    fn panic_record_keeps_context_location_and_payload() {
        let payload = String::from("unexpected state");
        let message = panic_message("worker tick", "worker", Some("lib.rs:42:7"), &payload);
        assert!(message.contains("context=worker tick"));
        assert!(message.contains("thread=worker"));
        assert!(message.contains("location=lib.rs:42:7"));
        assert!(message.contains("payload=unexpected state"));
    }

    #[test]
    fn crash_records_go_to_the_main_and_crash_logs() {
        let dir = temp_dir();
        let log_path = dir.join("vidi-vice.log");
        let log_previous = dir.join("vidi-vice.prev.log");
        let crash_path = dir.join("vidi-vice-crash.log");
        let crash_previous = dir.join("vidi-vice-crash.prev.log");
        let (sender, receiver) = mpsc::sync_channel(2);
        let writer = thread::spawn(move || {
            writer_loop(
                receiver,
                log_path,
                log_previous,
                crash_path.clone(),
                crash_previous,
                None,
            );
            crash_path
        });
        sender
            .send(Message::Record(record(Level::Crash, "caught Rust panic")))
            .expect("queue crash record");
        sender.send(Message::Stop).expect("queue shutdown");
        let crash_path = writer.join().expect("join log writer");
        let main_text = fs::read_to_string(dir.join("vidi-vice.log")).expect("read main log");
        let crash_text = fs::read_to_string(crash_path).expect("read crash log");
        assert!(main_text.contains("[CRASH] [test] caught Rust panic"));
        assert!(crash_text.contains("[CRASH] [test] caught Rust panic"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn user_profile_is_redacted_and_multiline_messages_are_flattened() {
        let slash = char::from(92);
        let newline = char::from(10);
        let message = format!(
            "path C:{slash}Users{slash}Player{slash}AppData{slash}Local{slash}worldsmith{slash}settings.txt{newline}failed"
        );
        let profile = format!("C:{slash}Users{slash}Player");
        let expected = format!(
            "<USER>{slash}AppData{slash}Local{slash}worldsmith{slash}settings.txt{slash}nfailed"
        );
        let line = format_line(7, &record(Level::Error, &message), Some(&profile));
        assert!(line.contains(&expected));
        assert!(!line.contains(&profile));
    }

    #[test]
    fn log_rotation_keeps_the_previous_file_and_starts_a_new_one() {
        let dir = temp_dir();
        let path = dir.join("vidi-vice.log");
        let previous = dir.join("vidi-vice.prev.log");
        let mut sink = LogSink::new(path.clone(), previous.clone(), 30);
        let newline = char::from(10);
        let first = format!("first record{newline}");
        let second = format!("second record{newline}");
        let third = format!("third record{newline}");
        sink.append_line(first.as_bytes())
            .expect("write first record");
        sink.append_line(second.as_bytes())
            .expect("write second record");
        sink.append_line(third.as_bytes())
            .expect("rotate and write third record");
        sink.flush().expect("flush rotated log");
        let current = fs::read_to_string(path).expect("read current log");
        let old = fs::read_to_string(previous).expect("read previous log");
        assert_eq!(current, third);
        assert_eq!(old, format!("{first}{second}"));
        let _ = fs::remove_dir_all(dir);
    }
}
