//! Bounded worker queue with cancellation, job progress reporting and virtual-time debouncing.

use crate::state::{Job, Opening, Spawn, State};
use ddon_client::{BuildNumber, ClientBuild, Platform};
use ddon_export::stage::Layer;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

/// A shared cooperative cancellation flag.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    /// A fresh, uncancelled token.
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    /// Marks the token as cancelled.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// Whether cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Progress of one background task, as `(done, total)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobProgress {
    /// Human-readable label of the task.
    pub label: String,
    /// Completed work units.
    pub done: usize,
    /// Total work units.
    pub total: usize,
}

impl JobProgress {
    /// A new progress entry.
    pub fn new(label: impl Into<String>, done: usize, total: usize) -> Self {
        Self {
            label: label.into(),
            done,
            total,
        }
    }

    /// The progress formatted for the status bar.
    pub fn summary(&self) -> String {
        if self.total > 1 {
            format!("{} ({}/{})", self.label, self.done, self.total)
        } else {
            self.label.clone()
        }
    }
}

struct QueuedJob {
    cancel: CancelToken,
    job: Job,
}

struct QueueState {
    pending: VecDeque<QueuedJob>,
    shutdown: bool,
    capacity: usize,
}

struct QueueInner {
    state: Mutex<QueueState>,
    not_empty: Condvar,
    not_full: Condvar,
    active: AtomicUsize,
}

impl QueueInner {
    fn submit(&self, cancel: CancelToken, job: Job) {
        if cancel.is_cancelled() {
            return;
        }
        let Ok(mut guard) = self.state.lock() else {
            return;
        };
        guard.pending.retain(|item| !item.cancel.is_cancelled());
        while !guard.shutdown && guard.pending.len() >= guard.capacity {
            let Ok(next) = self.not_full.wait(guard) else {
                return;
            };
            guard = next;
            guard.pending.retain(|item| !item.cancel.is_cancelled());
        }
        if guard.shutdown || cancel.is_cancelled() {
            return;
        }
        guard.pending.push_back(QueuedJob { cancel, job });
        drop(guard);
        self.not_empty.notify_one();
    }

    fn worker_loop(self: &Arc<Self>) {
        loop {
            let next = {
                let Ok(mut guard) = self.state.lock() else {
                    return;
                };
                while !guard.shutdown && guard.pending.is_empty() {
                    let Ok(waited) = self.not_empty.wait(guard) else {
                        return;
                    };
                    guard = waited;
                }
                if let Some(item) = guard.pending.pop_front() {
                    self.not_full.notify_one();
                    item
                } else if guard.shutdown {
                    return;
                } else {
                    continue;
                }
            };
            if next.cancel.is_cancelled() {
                continue;
            }
            self.active.fetch_add(1, Ordering::AcqRel);
            (next.job)();
            self.active.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

/// A fixed-size pool of worker threads backed by a bounded FIFO queue.
pub struct JobQueue {
    inner: Arc<QueueInner>,
    workers: Vec<JoinHandle<()>>,
}

impl JobQueue {
    /// Starts `workers` threads (at least 1) serving a bounded queue of `capacity` jobs (at
    /// least 1).
    pub fn new(workers: usize, capacity: usize) -> Self {
        let count = workers.max(1);
        let inner = Arc::new(QueueInner {
            state: Mutex::new(QueueState {
                pending: VecDeque::new(),
                shutdown: false,
                capacity: capacity.max(1),
            }),
            not_empty: Condvar::new(),
            not_full: Condvar::new(),
            active: AtomicUsize::new(0),
        });
        let mut handles = Vec::with_capacity(count);
        for index in 0..count {
            let shared = Arc::clone(&inner);
            if let Ok(handle) = std::thread::Builder::new()
                .name(format!("ddon-gui-worker-{index}"))
                .spawn(move || shared.worker_loop())
            {
                handles.push(handle);
            }
        }
        Self {
            inner,
            workers: handles,
        }
    }

    /// A default pool sized for interactive work: between 2 and 4 workers and 256 queued jobs.
    pub fn interactive() -> Self {
        let workers =
            std::thread::available_parallelism().map_or(2, |count| count.get().clamp(2, 4));
        Self::new(workers, 256)
    }

    /// Enqueues `job` with cooperative cancellation `cancel`.
    pub fn submit(&self, cancel: CancelToken, job: Job) {
        self.inner.submit(cancel, job);
    }

    /// A [`Spawn`] handle that submits jobs into this queue.
    pub fn spawn(&self) -> Spawn {
        let inner = Arc::clone(&self.inner);
        Arc::new(move |job| inner.submit(CancelToken::new(), job))
    }

    /// How many worker threads are currently running a job.
    pub fn active(&self) -> usize {
        self.inner.active.load(Ordering::Acquire)
    }

    /// How many jobs are waiting in the queue.
    pub fn queued(&self) -> usize {
        self.inner
            .state
            .lock()
            .map_or(0, |guard| guard.pending.len())
    }
}

impl Drop for JobQueue {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.inner.state.lock() {
            guard.shutdown = true;
        }
        self.inner.not_empty.notify_all();
        self.inner.not_full.notify_all();
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

/// Virtual-clock debouncer for interactive text filters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Debounce {
    delay_secs: f64,
    pending_since: Option<f64>,
}

impl Debounce {
    /// A debouncer waiting `delay_secs` seconds of quiet before firing.
    pub const fn new(delay_secs: f64) -> Self {
        Self {
            delay_secs: if delay_secs < 0.0 { 0.0 } else { delay_secs },
            pending_since: None,
        }
    }

    /// Changes the debounce delay in seconds.
    pub const fn set_delay(&mut self, delay_secs: f64) {
        self.delay_secs = if delay_secs < 0.0 { 0.0 } else { delay_secs };
    }

    /// The configured delay in seconds.
    pub const fn delay(&self) -> f64 {
        self.delay_secs
    }

    /// Records an edit at virtual time `now`.
    pub const fn edit(&mut self, now: f64) {
        self.pending_since = Some(now);
    }

    /// Cancels any pending trigger (for example when cleared or flushed immediately).
    pub const fn cancel(&mut self) {
        self.pending_since = None;
    }

    /// Whether a trigger is waiting to fire.
    pub const fn is_pending(&self) -> bool {
        self.pending_since.is_some()
    }

    /// Checks whether the debounce window has elapsed at `now`. Returns `true` once when the
    /// pending edit becomes ready and clears the pending mark.
    pub fn poll(&mut self, now: f64) -> bool {
        let Some(since) = self.pending_since else {
            return false;
        };
        if now - since >= self.delay_secs {
            self.pending_since = None;
            true
        } else {
            false
        }
    }

    /// Remaining seconds before the pending edit triggers at `now`.
    pub fn remaining(&self, now: f64) -> Option<f64> {
        let since = self.pending_since?;
        Some((self.delay_secs - (now - since)).max(0.0))
    }
}

/// Computes active background jobs and their `(done, total)` progress from `state`.
pub fn active_jobs(state: &State, catalogue_loading: bool) -> Vec<JobProgress> {
    let mut jobs = Vec::new();
    if let Opening::Indexing(name) = &state.opening {
        jobs.push(JobProgress::new(format!("Indexing {name}"), 0, 1));
    }
    if state.rescanning {
        jobs.push(JobProgress::new("Rescanning", 0, 1));
    }
    if catalogue_loading && matches!(state.opening, Opening::Open(_)) {
        jobs.push(JobProgress::new("Catalogue", 0, 1));
    }
    if let Some(stage) = &state.game.stage {
        let mut total = 0usize;
        let mut done = 0usize;
        for file in &stage.plan.files {
            if file.layer == Layer::ScrollCollision || stage.showing.layers.contains(&file.layer) {
                total += 1;
                if file.built.is_some() {
                    done += 1;
                }
            }
        }
        if total > 0 && done < total {
            jobs.push(JobProgress::new(
                format!("Stage {}", stage.plan.number),
                done,
                total,
            ));
        }
    }
    if let Some(map) = &state.game.map {
        let total: usize = map.images.iter().map(Vec::len).sum();
        let done: usize = map
            .images
            .iter()
            .flatten()
            .filter(|tile| tile.is_some())
            .count();
        if total > 0 && done < total {
            jobs.push(JobProgress::new(
                format!("Map {}", map.plan.name),
                done,
                total,
            ));
        }
    }
    if state.is_rastering_screen() {
        jobs.push(JobProgress::new("Rastering screen", 0, 1));
    }
    if let crate::search::ContentIndexState::Building(progress) = &state.content_index {
        let done = progress.done.load(Ordering::Acquire);
        let total = progress.total.load(Ordering::Acquire).max(1);
        jobs.push(JobProgress::new("Content index", done, total));
    }
    jobs
}

/// Epoch-stamped sender passed to an [`AsyncJob`] worker so stale completions from cancelled or
/// cleared requests are discarded automatically on poll.
pub struct JobSender<K, V> {
    epoch: u64,
    sender: Sender<(u64, K, V)>,
}

impl<K, V> JobSender<K, V> {
    /// Sends a completed result stamped with this request's epoch.
    pub fn send(&self, key: K, value: V) {
        let _ = self.sender.send((self.epoch, key, value));
    }
}

/// Single-slot background task runner that cancels superseded requests and delivers the latest
/// completed result without stalling the UI thread.
pub struct AsyncJob<K, V> {
    epoch: u64,
    in_flight: Option<(K, CancelToken)>,
    completed: Option<(K, V)>,
    sender: Sender<(u64, K, V)>,
    receiver: Receiver<(u64, K, V)>,
}

impl<K, V> Default for AsyncJob<K, V> {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self {
            epoch: 0,
            in_flight: None,
            completed: None,
            sender,
            receiver,
        }
    }
}

impl<K: Clone + PartialEq, V> AsyncJob<K, V> {
    /// Drains any completed background results from the worker channel, ignoring stale messages
    /// from superseded epochs.
    pub fn poll(&mut self) {
        while let Ok((msg_epoch, key, value)) = self.receiver.try_recv() {
            if msg_epoch != self.epoch {
                continue;
            }
            if self
                .in_flight
                .as_ref()
                .is_some_and(|(active, _)| active == &key)
            {
                self.in_flight = None;
            }
            self.completed = Some((key, value));
        }
    }

    /// Cancels any pending background request without discarding already completed results.
    pub fn cancel(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        if let Some((_, token)) = self.in_flight.take() {
            token.cancel();
        }
    }

    /// Cancels any pending background request and clears any cached completed result.
    pub fn clear(&mut self) {
        self.cancel();
        self.completed = None;
    }

    /// Returns the cached result for `key`, or spawns a cancellable background request via
    /// `spawn` and returns `None` until the worker finishes (or immediately if `spawn` runs
    /// synchronously).
    pub fn get_or_spawn(
        &mut self,
        key: &K,
        spawn: impl FnOnce(CancelToken, JobSender<K, V>),
    ) -> Option<&V> {
        self.poll();
        if self.completed.as_ref().is_some_and(|(k, _)| k == key) {
            return self.completed.as_ref().map(|(_, v)| v);
        }
        let already_running = self
            .in_flight
            .as_ref()
            .is_some_and(|(k, token)| k == key && !token.is_cancelled());
        if !already_running {
            self.cancel();
            let job_sender = JobSender {
                epoch: self.epoch,
                sender: self.sender.clone(),
            };
            let token = CancelToken::new();
            self.in_flight = Some((key.clone(), token.clone()));
            spawn(token, job_sender);
            self.poll();
        }
        self.completed
            .as_ref()
            .filter(|(k, _)| k == key)
            .map(|(_, v)| v)
    }
}

/// Parses a user-entered build name into a [`ClientBuild`]: recognizes an 8-digit build
/// number token and optional `pc`/`ps4` platform tokens, keeping `fallback` otherwise.
pub fn parse_build_name(name: &str, fallback: Platform) -> ClientBuild {
    let mut platform = fallback;
    let mut number = None;
    for token in name.split(|c: char| !c.is_ascii_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        if token.eq_ignore_ascii_case("ps4") {
            platform = Platform::Ps4;
        } else if token.eq_ignore_ascii_case("pc") {
            platform = Platform::Pc;
        } else if number.is_none()
            && let Ok(parsed) = token.parse::<BuildNumber>()
        {
            number = Some(parsed);
        }
    }
    ClientBuild { platform, number }
}
