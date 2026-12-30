//! Reads from the game's files, done by threads of ours (docs/PC_SYSTEM.md, "Files").
//!
//! The console had a piece of hardware that read, unpacked and put in place what the engine asked for. Here a few threads do: each takes the next
//! read, has it from Windows, unpacks it into its place and says that it has landed. What is urgent goes first, but not at the cost of everything
//! else ([`Lanes`]).
//!
//! What is damaged in memory is taken from the drive ([`Reads::from_drive`]): from upstream 6c3248b9 (GPL-3.0-or-later).

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use vcrr_formats::bcpack::{self, Tables};
use windows_sys::Win32::System::Threading::{INFINITE, WaitOnAddress, WakeByAddressAll};

use super::files::File;
use super::shield;
use super::store::{Key, Store};
use super::warm::{self, Warm};
use crate::render::{Landing, landed, landing};

/// What was done to a file's bytes, and has to be undone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Packing {
    None,
    /// zlib.
    Stream,
    /// A texture of the format BC1…BC7, by that number, packed the console's own way.
    Blocks(u8),
}

/// Where a read has its bytes from.
#[derive(Clone, Copy)]
pub(super) enum Source {
    /// This file, from this byte on.
    File(&'static File, u64),
    /// Memory of the engine's.
    Memory(usize),
}

/// One read: so many bytes, unpacked to so many, to an address.
#[derive(Clone, Copy)]
pub(super) struct Read {
    pub(super) from: Source,
    pub(super) stored: u32,
    pub(super) packing: Packing,
    pub(super) to: usize,
    pub(super) bytes: u32,
}

/// How many reads somebody waits for are still on their way.
#[derive(Default)]
pub(super) struct Left {
    reads: AtomicU32,
    /// How many of them did not work.
    failed: AtomicU32,
    /// Somebody has asked whether they are all there while they were not: who asked first has the lowest number.
    asked: AtomicU64,
}

/// How many of those there are now.
static ASKED: AtomicU32 = AtomicU32::new(0);

impl Left {
    pub(super) fn none(&self) -> bool {
        self.reads.load(SeqCst) == 0
    }

    pub(super) fn add(&self, reads: usize) {
        self.reads.fetch_add(reads as u32, SeqCst);
    }

    /// Somebody would go on if they were all there.
    pub(super) fn ask(&self) {
        static NUMBERS: AtomicU64 = AtomicU64::new(1);
        if self.asked.load(Relaxed) != 0 || self.none() {
            return;
        }
        if self.asked.compare_exchange(0, NUMBERS.fetch_add(1, Relaxed), SeqCst, SeqCst).is_ok() {
            ASKED.fetch_add(1, SeqCst);
            if self.none() {
                self.answered();
            }
        }
    }

    fn answered(&self) {
        if self.asked.swap(0, SeqCst) != 0 {
            ASKED.fetch_sub(1, SeqCst);
        }
    }

    fn one_less(&self, ok: bool) {
        if !ok {
            self.failed.fetch_add(1, SeqCst);
        }
        if self.reads.fetch_sub(1, SeqCst) == 1 {
            self.answered();
            // SAFETY: an address nobody writes through here.
            unsafe { WakeByAddressAll(self.reads.as_ptr().cast()) };
        }
    }

    /// Until there are none.
    pub(super) fn wait(&self) {
        let mut began = None;
        loop {
            let left = self.reads.load(SeqCst);
            if left == 0 {
                if let Some(since) = began && let Some(reads) = READS.get() {
                    reads.counts.blocked.fetch_max(Instant::now().duration_since(since).as_micros() as u64, Relaxed);
                }
                return;
            }
            began.get_or_insert_with(Instant::now);
            // SAFETY: both hold four bytes; it returns when they differ, or somebody says that they do.
            unsafe { WaitOnAddress(self.reads.as_ptr().cast(), (&raw const left).cast(), 4, INFINITE) };
        }
    }
}

/// A read on its way.
pub(super) struct Underway {
    read: Read,
    landing: Landing,
    left: Arc<Left>,
    since: Instant,
    queued: Instant,
    /// Number of consecutive pieces of this submission remaining, including this one.
    run: usize,
    number: u64,
    lane: usize,
}

impl Underway {
    /// (The renderer is asked at once where it goes: what a texture is read into is known by its address only until all of it is there.)
    pub(super) fn new(read: Read, left: Arc<Left>) -> Underway {
        let landing = landing(read.to, read.bytes as usize);
        let since = Instant::now();
        Underway { landing, read, left, since, queued: since, run: 1, number: 0, lane: URGENT }
    }

    /// What it takes of the threads' time, more or less.
    fn cost(&self) -> u64 {
        (16 << 10) + u64::from(self.read.stored.max(self.read.bytes))
    }
}

/// How urgent a read is: what plays next, what the player is about to see, the rest.
pub(super) const URGENT: usize = 0;
pub(super) const SOON: usize = 1;
pub(super) const SOMETIME: usize = 2;

/// The reads nobody has begun yet, by how urgent they are. Each kind pays for what it takes, the more urgent ones less, and the one that has paid
/// least is next.
///
/// What is urgent is done in the order it came in: the engine reads its textures into a ring of sixteen places and gives them back in that order. It
/// asks only for the oldest of those. So when it asks for something else, it waits for that, and what it asked for first goes before the oldest,
/// [`Lanes::BEFORE`] times in a row at the most. (From VCRR's `crates/vcrr-hle/src/modules/dstorage.rs`, GPL-3.0-or-later, which has it from external
/// v0.9.1. `VCRR_DSTORAGE_BARRIER_PRIO=0`: only in the order.)
struct Lanes {
    waiting: [VecDeque<Underway>; 3],
    paid: [u64; 3],
    /// How often in a row something went before the oldest; nothing: it never does.
    before: Option<u32>,
    rebase: bool,
    /// So many threads at the most do what is wanted sometime while something else keeps coming (`None`: all of them may).
    most: Option<usize>,
    /// How many do.
    sometime: usize,
    /// When something more urgent came last.
    pressed: Option<Instant>,
}

impl Default for Lanes {
    fn default() -> Lanes {
        Lanes { waiting: Default::default(), paid: [0; 3], before: Some(0), rebase: true, most: None, sometime: 0, pressed: None }
    }
}

impl Lanes {
    const PRICE: [u64; 3] = [1, 4, 16];
    const BEFORE: u32 = 3;
    /// So long after the last of the more urgent reads one thread stays free for the next.
    const PRESSED: Duration = Duration::from_millis(250);

    fn add(&mut self, lane: usize, reads: impl Iterator<Item = Underway>) {
        // (One that had nothing to do cannot save up for later.)
        if self.waiting[lane].is_empty() {
            if let Some(least) = (0..3).filter(|&other| !self.waiting[other].is_empty()).map(|other| self.paid[other]).min() {
                self.paid[lane] = self.paid[lane].max(least);
            } else if self.rebase {
                // A lane that ran alone in the previous burst must not owe the next one
                // its entire cost. Otherwise background work can outrank a new urgent burst.
                self.paid = [0; 3];
                self.before = self.before.map(|_| 0);
            }
        }
        let queued = Instant::now();
        if lane != SOMETIME {
            self.pressed = Some(queued);
        }
        self.waiting[lane].extend(reads.map(|read| Underway { lane, queued, ..read }));
    }

    /// Which of the urgent ones goes before the oldest.
    fn awaited(&self) -> Option<usize> {
        if ASKED.load(Relaxed) == 0 || self.before.is_none_or(|n| n >= Self::BEFORE) {
            return None;
        }
        let waiting = &self.waiting[URGENT];
        let oldest = &waiting.front()?.left;
        // Only a run's head can win (same Left, earliest index). Removing it leaves
        // every other piece's suffix length valid, even for a barrier overtaking FIFO.
        let mut best = (u64::MAX, usize::MAX);
        let mut i = 0;
        while let Some(one) = waiting.get(i) {
            if !Arc::ptr_eq(&one.left, oldest) {
                let asked = one.left.asked.load(Relaxed);
                if asked != 0 {
                    best = best.min((asked, i));
                }
            }
            i += one.run;
        }
        (best.1 != usize::MAX).then_some(best.1)
    }

    /// Whether one more thread may do what is wanted sometime. If all of them did, a texture the player is about to see would wait until one is
    /// through with it.
    fn may(&self) -> bool {
        self.most.is_none_or(|most| self.sometime < most || self.pressed.is_none_or(|at| at.elapsed() >= Self::PRESSED))
    }

    /// A thread is through with what it took from this lane.
    fn over(&mut self, lane: usize) {
        self.sometime -= usize::from(lane == SOMETIME);
    }

    /// Somebody who sleeps could do something: he may have found only what he was not to begin.
    fn spare(&self) -> bool {
        self.most.is_some() && !self.waiting[SOMETIME].is_empty() && self.may()
    }

    fn next(&mut self) -> Option<Underway> {
        let lane = (0..3).filter(|&lane| !self.waiting[lane].is_empty() && (lane != SOMETIME || self.may())).min_by_key(|&lane| self.paid[lane])?;
        let first = if lane == URGENT { self.awaited() } else { None };
        if lane == URGENT {
            self.before = self.before.map(|n| if first.is_some() { n + 1 } else { 0 });
        }
        let next = self.waiting[lane].remove(first.unwrap_or(0))?;
        self.paid[lane] += next.cost() * Self::PRICE[lane];
        self.sometime += usize::from(lane == SOMETIME);
        Some(next)
    }

    /// What comes behind this one, as far as anyone knows by now.
    fn behind(&self, lane: usize, guard: bool) -> Option<Read> {
        if guard && self.waiting[..lane].iter().any(|q| !q.is_empty()) {
            return None;
        }
        self.waiting[lane].front().map(|next| next.read)
    }
}

fn group(reads: &mut [Underway]) {
    for run in reads.chunk_by_mut(|a, b| Arc::ptr_eq(&a.left, &b.left)) {
        for (i, piece) in run.iter_mut().rev().enumerate() {
            piece.run = i + 1;
        }
    }
}

/// The bytes something is being read into, for whoever wants to give that memory to somebody else.
#[derive(Default)]
struct Places {
    /// By where they begin (and by the read's number: there may be two), up to [`Places::SHORT`] bytes of them.
    short: BTreeMap<(usize, u64), usize>,
    long: Vec<(usize, u64, usize)>,
}

impl Places {
    const SHORT: usize = 1 << 20;

    fn add(&mut self, at: usize, number: u64, bytes: usize) {
        if bytes <= Self::SHORT {
            self.short.insert((at, number), bytes);
        } else {
            self.long.push((at, number, bytes));
        }
    }

    fn remove(&mut self, at: usize, number: u64) {
        if self.short.remove(&(at, number)).is_none() {
            self.long.retain(|&(_, other, _)| other != number);
        }
    }

    fn any_in(&self, at: usize, bytes: usize) -> bool {
        let end = at.saturating_add(bytes);
        let meets = |from: usize, bytes: usize| from < end && from.saturating_add(bytes) > at;
        let first = at.saturating_sub(Self::SHORT);
        self.short.range((first, 0)..(end, 0)).any(|(&(from, _), &bytes)| meets(from, bytes)) || self.long.iter().any(|&(from, _, bytes)| meets(from, bytes))
    }
}

/// What has been done since the last time somebody asked.
#[derive(Default)]
struct Counts {
    reads: AtomicU64,
    stored: AtomicU64,
    bytes: AtomicU64,
    kept: AtomicU64,
    reading: AtomicU64,
    unpacking: AtomicU64,
    /// The longest a read has waited for its turn, in microseconds.
    waited: AtomicU64,
    started: [AtomicU64; 3],
    queue_us: [AtomicU64; 3],
    blocked: AtomicU64,
    prefetch_us: AtomicU64,
    to_decode_us: AtomicU64,
    zlib_us: AtomicU64,
    bcpack_us: AtomicU64,
    failed: AtomicU64,
}

/// The threads and what they have to do.
struct Reads {
    lanes: Mutex<Lanes>,
    more: Condvar,
    places: Mutex<Places>,
    numbers: AtomicU64,
    store: Option<Store>,
    warm: Warm,
    tables: Option<Tables>,
    counts: Counts,
    group: bool,
    lazy_places: bool,
    guard: bool,
    unpin: bool,
    shield: ReaderShield,
}

static READS: OnceLock<Reads> = OnceLock::new();

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(|e| e.into_inner())
}

/// What a thread keeps for its reads.
#[derive(Default)]
struct Room {
    packed: Vec<u8>,
    other: Vec<u8>,
    unpacker: Option<vcrr_deflate::Decompressor>,
}

impl Room {
    const KEPT: usize = 16 << 20;

    /// What only one read in many has needed goes again.
    fn tidy(&mut self) {
        for buffer in [&mut self.packed, &mut self.other] {
            if buffer.capacity() > Self::KEPT {
                *buffer = Vec::new();
            }
        }
    }
}

/// What is wrong with a read.
enum Wrong {
    /// Its bytes are not to be had.
    Gone(String),
    /// They make no sense.
    Damaged(String),
}

impl<T: Into<String>> From<T> for Wrong {
    fn from(why: T) -> Wrong {
        Wrong::Damaged(why.into())
    }
}

/// The first so many bytes of a buffer, which grows for them. Where the PC has no memory left for that, `free` gives back what can be done without, and
/// it is tried once more; none: there is none then either. (From VCRR's `crates/vcrr-hle/src/modules/dstorage.rs`, GPL-3.0-or-later.)
fn part(buffer: &mut Vec<u8>, bytes: usize, free: impl FnOnce()) -> Option<&mut [u8]> {
    if buffer.len() < bytes {
        // Doubling a 9 MiB buffer for a 10 MiB read would make tidy discard it immediately.
        // Keep geometric growth up to the limit and ask only for the bytes needed above it.
        let room = if bytes > buffer.capacity() && buffer.capacity() > Room::KEPT / 2 && pool_opt() {
            buffer.try_reserve_exact(bytes.max(Room::KEPT) - buffer.len())
        } else {
            buffer.try_reserve(bytes - buffer.len())
        };
        if room.is_err() {
            *buffer = Vec::new();
            free();
            buffer.try_reserve_exact(bytes).ok()?;
        }
        buffer.resize(bytes, 0);
    }
    Some(&mut buffer[..bytes])
}

/// What [`Lanes::before`] begins with, as the player says.
fn ordered(asked: Option<&str>) -> Option<u32> {
    let off = asked.is_some_and(|v| ["0", "off", "false", "no"].iter().any(|w| v.trim().eq_ignore_ascii_case(w)));
    (!off).then_some(0)
}

pub(super) fn enabled(name: &str) -> bool {
    shield::on(std::env::var(name).ok().as_deref(), true)
}

pub(super) fn pool_opt() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| enabled("VCRR_PC_STREAM_POOL_OPT"))
}

/// Size the automatic pool using the whole process, including CPUs outside the frame mask.
/// VCRR_PC_READ_WORKERS=0 keeps Native's base pool. An explicit size still wins.
fn workers(base: usize, logical: usize, scale: bool, asked: Option<&str>) -> usize {
    match asked.and_then(|v| v.trim().parse::<usize>().ok()) {
        Some(0) => return base.max(1),
        Some(n) => return n.min(16),
        None => {}
    }
    let floor = match logical {
        20.. => 8,
        16.. if scale => 6,
        12.. if scale => 5,
        _ => 1,
    };
    let count = base.max(floor);
    if scale && logical != 0 { count.min((logical / 2).max(1)) } else { count }
}

/// How many of the threads may do what is wanted sometime while the rest keeps coming. (With fewer than three, one is too many to go without.)
/// `VCRR_PC_FILES_OPT2=0`: all of them.
fn background(workers: usize, on: bool) -> Option<usize> {
    (on && workers >= 3).then(|| workers - 1)
}

#[derive(Clone, Copy)]
enum ReaderShield {
    Late { large: bool },
    UrgentMips,
    Full,
}

impl ReaderShield {
    fn new(logical: usize, frame_threads: usize, scale: bool, asked: Option<&str>) -> Self {
        let large = frame_threads > 16;
        if shield::on(asked, large) {
            Self::Full
        } else if scale && logical >= 12 && shield::on(asked, true) {
            // On a smaller frame mask, lift just reader zero for urgent textures.
            Self::UrgentMips
        } else {
            Self::Late { large }
        }
    }

    fn lift(self, reader: usize, urgent: bool, texture: bool, waited: Duration) -> shield::Lift {
        let (on, large) = match self {
            Self::Late { large } => (false, large),
            Self::UrgentMips => (reader == 0 && urgent && texture, false),
            Self::Full => (true, true),
        };
        // Lift::Most requests HIGHEST. Keep every reader at or below ABOVE_NORMAL.
        match shield::lift(on, large, reader, urgent, texture, waited) {
            shield::Lift::No => shield::Lift::No,
            shield::Lift::Step | shield::Lift::Most => shield::Lift::Step,
        }
    }
}

impl Reads {
    fn new(store: Option<Store>, shield: ReaderShield) -> Reads {
        let tables = Tables::builtin().inspect_err(|why| tracing::error!("files: no packed texture can be read: {why:?}")).ok();
        Reads {
            lanes: Mutex::new(Lanes {
                before: ordered(std::env::var("VCRR_DSTORAGE_BARRIER_PRIO").ok().as_deref()),
                rebase: enabled("VCRR_PC_READ_REBASE"),
                ..Default::default()
            }),
            more: Condvar::new(),
            places: Mutex::default(),
            numbers: AtomicU64::new(1),
            store,
            warm: Warm::asked(),
            tables,
            counts: Counts::default(),
            group: enabled("VCRR_PC_READ_BATCH"),
            lazy_places: enabled("VCRR_PC_READ_PLACES"),
            guard: enabled("VCRR_PC_PREFETCH_GUARD"),
            unpin: shield::on(std::env::var("VCRR_PC_READ_UNPIN").ok().as_deref(), false),
            shield,
        }
    }

    /// Begins with these, when their turn comes.
    fn start(&self, lane: usize, mut reads: Vec<Underway>) {
        if self.group && lane == URGENT {
            group(&mut reads);
        }
        let first = self.numbers.fetch_add(reads.len() as u64, Relaxed);
        {
            // Texture-only batches never use the pool's destination index. Publish all
            // other destinations under one guard before making any reads runnable.
            let mut places = (!self.lazy_places).then(|| lock(&self.places));
            for (underway, number) in reads.iter_mut().zip(first..) {
                if matches!(underway.landing, Landing::There) {
                    underway.number = number;
                    places.get_or_insert_with(|| lock(&self.places)).add(underway.read.to, number, underway.read.bytes as usize);
                }
            }
        }
        let n = reads.len();
        lock(&self.lanes).add(lane, reads.into_iter());
        if n == 1 { self.more.notify_one() } else { self.more.notify_all() }
    }

    /// What each thread does; the first ones are lifted ([`shield`]).
    fn work(&self, reader: usize) {
        let mut room = Room::default();
        let mut done = None;
        loop {
            let (next, behind, spare) = {
                let mut lanes = lock(&self.lanes);
                if let Some(lane) = done.take() {
                    lanes.over(lane);
                }
                loop {
                    if let Some(next) = lanes.next() {
                        let behind = lanes.behind(next.lane, self.guard);
                        break (next, behind, lanes.spare());
                    }
                    lanes = self.more.wait(lanes).unwrap_or_else(|e| e.into_inner());
                }
            };
            done = Some(next.lane);
            if spare {
                self.more.notify_one();
            }
            let now = Instant::now();
            let waited = now.duration_since(next.since);
            self.counts.started[next.lane].fetch_add(1, Relaxed);
            self.counts.queue_us[next.lane].fetch_max(now.duration_since(next.queued).as_micros() as u64, Relaxed);
            self.counts.waited.fetch_max(waited.as_micros() as u64, Relaxed);
            let texture = matches!(next.landing, Landing::Texture(..));
            let urgent = next.lane != SOMETIME;
            let critical = next.left.asked.load(Relaxed) != 0 || shield::late(urgent, waited) || urgent && texture;
            crate::engine::placement::behind(!(self.unpin && critical && reader < shield::READERS));
            let raised = shield::raise(self.shield.lift(reader, urgent, texture, waited));
            super::quiet::next(urgent, texture);
            self.finish(next, &mut room, behind.filter(|_| !self.guard || !critical));
            drop(raised);
        }
    }

    /// Does a read, and says so. Meanwhile the disk can look for what comes behind it.
    fn finish(&self, underway: Underway, room: &mut Room, behind: Option<Read>) {
        let Underway { read, landing, left, number, queued, .. } = underway;
        if let Some(read) = behind {
            let began = Instant::now();
            self.soon(&read);
            self.counts.prefetch_us.fetch_max(began.elapsed().as_micros() as u64, Relaxed);
        }
        let there = matches!(landing, Landing::There);
        let ok = !matches!(landing, Landing::Across) && self.do_it(&read, room, queued);
        self.counts.reads.fetch_add(1, Relaxed);
        if !ok {
            self.counts.failed.fetch_add(1, Relaxed);
        }
        landed(landing, read.bytes as usize, ok);
        // Inline reads (number zero) were never registered.
        if there && (number != 0 || !self.lazy_places) {
            lock(&self.places).remove(read.to, number);
        }
        left.one_less(ok);
    }

    fn soon(&self, read: &Read) {
        let Source::File(file, at) = read.from else { return };
        // (Of what was kept the file's own bytes are not read.)
        let kept = match (read.packing, &self.store) {
            (Packing::Blocks(format), Some(store)) => store.has(&Key::new(file, at, read.stored, read.bytes, format)),
            (Packing::Stream, _) => self.streamed(read).is_some_and(|key| self.warm.has(&key)),
            _ => false,
        };
        if !kept && read.bytes != 0 && read.to != 0 {
            file.soon(at, read.stored.into());
        }
    }

    /// Whether the bytes are in their place. If not, there are noughts.
    fn do_it(&self, read: &Read, room: &mut Room, queued: Instant) -> bool {
        if read.bytes == 0 {
            return true;
        }
        if read.to == 0 {
            said(read, "there is no place for it");
            return false;
        }
        // SAFETY: the place is the engine's for this read, or the renderer's, which has as many bytes; nobody else touches it until it has landed.
        let out = unsafe { std::slice::from_raw_parts_mut(read.to as *mut u8, read.bytes as usize) };
        let (mut why, mut damaged) = (String::new(), true);
        // (Damaged bytes are read once more.)
        for _ in 0..2 {
            let done = self.unpacked(read, out, room, queued);
            room.tidy();
            match done {
                Ok(n) => {
                    out[n..].fill(0);
                    self.counts.stored.fetch_add(u64::from(read.stored), Relaxed);
                    self.counts.bytes.fetch_add(n as u64, Relaxed);
                    return true;
                }
                Err(Wrong::Damaged(wrong)) => why = wrong,
                Err(Wrong::Gone(wrong)) => {
                    (why, damaged) = (wrong, false);
                    break;
                }
            }
        }
        // (What is not packed cannot be told to be damaged: it only does not fit.)
        if let (true, Source::File(file, at)) = (damaged && read.packing != Packing::None, read.from) {
            let done = self.from_drive(read, file, at, out, room, queued);
            room.tidy();
            match done {
                Ok(n) => {
                    out[n..].fill(0);
                    self.counts.stored.fetch_add(u64::from(read.stored), Relaxed);
                    self.counts.bytes.fetch_add(n as u64, Relaxed);
                    static SAID: AtomicU64 = AtomicU64::new(0);
                    if SAID.fetch_add(1, Relaxed) < 32 {
                        tracing::warn!(
                            "files: {} bytes of {} at {at:#x} are damaged in the PC's memory ({why}); on the drive they are as they should be, and were taken from there",
                            read.stored,
                            file.name
                        );
                    }
                    return true;
                }
                Err(Wrong::Damaged(wrong)) => why = format!("{why}; from the drive itself, too: {wrong}"),
                Err(Wrong::Gone(wrong)) => why = format!("{why}; from the drive itself: {wrong}"),
            }
        }
        said(read, &why);
        out.fill(0);
        false
    }

    /// The same with the bytes the drive has, past Windows' copy in memory, which may be what is damaged.
    fn from_drive(&self, read: &Read, file: &File, at: u64, out: &mut [u8], room: &mut Room, queued: Instant) -> Result<usize, Wrong> {
        let began = Instant::now();
        let bytes = shield::disk(|| file.from_drive(at, read.stored as usize)).map_err(|e| Wrong::Gone(e.to_string()))?;
        self.counts.reading.fetch_add(began.elapsed().as_micros() as u64, Relaxed);
        self.unpacked(&Read { from: Source::Memory(bytes.as_ptr() as usize), ..*read }, out, room, queued)
    }

    /// How a stream's bytes are kept for a while ([`warm`]), if they are.
    fn streamed(&self, read: &Read) -> Option<warm::Key> {
        if read.packing != Packing::Stream || read.stored == 0 || !self.warm.takes(read.bytes as usize) {
            return None;
        }
        Some(match read.from {
            Source::File(file, at) => warm::Key::File(Key::new(file, at, read.stored, read.bytes, 0)),
            // SAFETY: the engine's memory, which has as many bytes until the read has landed.
            Source::Memory(at) => warm::Key::of_memory(unsafe { std::slice::from_raw_parts(at as *const u8, read.stored as usize) }, read.bytes),
        })
    }

    /// Fills `out` from its beginning on, and says how far.
    fn unpacked(&self, read: &Read, out: &mut [u8], room: &mut Room, queued: Instant) -> Result<usize, Wrong> {
        let stored = read.stored as usize;
        if read.packing == Packing::None {
            let out = out.get_mut(..stored).ok_or("it is longer than its place")?;
            self.have(read, out)?;
            return Ok(stored);
        }
        let stream = self.streamed(read);
        if let Some(n) = stream.as_ref().and_then(|key| self.warm.get(key, out)) {
            return Ok(n);
        }
        let Room { packed, other, unpacker } = room;
        let key = match (read.packing, read.from, &self.store) {
            (Packing::Blocks(format), Source::File(file, at), Some(store)) => {
                let key = Key::new(file, at, read.stored, read.bytes, format);
                let began = Instant::now();
                let n = store.get(&key, &file.name, out, other);
                self.counts.reading.fetch_add(began.elapsed().as_micros() as u64, Relaxed);
                if let Some(n) = n {
                    self.counts.kept.fetch_add(1, Relaxed);
                    return Ok(n);
                }
                Some((store, key, file))
            }
            _ => None,
        };
        let packed = match read.from {
            // SAFETY: the engine's memory, which has as many bytes until the read has landed.
            Source::Memory(at) => unsafe { std::slice::from_raw_parts(at as *const u8, stored) },
            Source::File(..) => {
                let free = || {
                    *other = Vec::new();
                    self.warm.let_go();
                    if let Some(store) = &self.store {
                        store.let_go();
                    }
                };
                let packed = part(packed, stored, free).ok_or_else(|| Wrong::Gone("the PC has no memory left for it".into()))?;
                self.have(read, packed)?;
                &*packed
            }
        };
        let began = Instant::now();
        // The worker decodes in place, with no separate decompression queue. Distinguish
        // time to the decoder (submission, queue, prefetch and I/O) from the decoder itself.
        let decoding = || {
            let now = Instant::now();
            self.counts.to_decode_us.fetch_max(now.duration_since(queued).as_micros() as u64, Relaxed);
            now
        };
        let n = match read.packing {
            Packing::Blocks(format) => {
                let tables = self.tables.as_ref().ok_or("there are no tables for it")?;
                let since = decoding();
                let decoded = bcpack::decode(format, packed, out, tables);
                self.counts.bcpack_us.fetch_max(since.elapsed().as_micros() as u64, Relaxed);
                decoded.map(|()| out.len()).map_err(|e| format!("a packed texture: {e:?}"))
            }
            _ => {
                if unpacker.is_none() {
                    *unpacker = vcrr_deflate::Decompressor::new();
                }
                let unpacker = unpacker.as_mut().ok_or("no memory to unpack it")?;
                // (What is kept is unpacked beside its place: the card's memory is slow to read.)
                let mut room = stream.and_then(|key| Some((key, self.warm.room(&key, out.len())?)));
                let since = decoding();
                let decoded = match &mut room {
                    Some((_, there)) if self.warm.uninit => unpacker.zlib_uninit(packed, &mut there.spare_capacity_mut()[..out.len()]),
                    Some((_, there)) => unpacker.zlib(packed, there),
                    None => unpacker.zlib(packed, out),
                };
                self.counts.zlib_us.fetch_max(since.elapsed().as_micros() as u64, Relaxed);
                let n = decoded.map_err(|e| format!("a packed stream: {e:?}"))?;
                if let Some((key, mut there)) = room {
                    // SAFETY: only a successful libdeflate result guarantees that exactly
                    // this prefix is initialized. The rest is never copied or cached.
                    unsafe { there.set_len(n) };
                    out[..n].copy_from_slice(&there);
                    self.warm.put(key, there);
                }
                Ok(n)
            }
        }?;
        self.counts.unpacking.fetch_add(began.elapsed().as_micros() as u64, Relaxed);
        if let Some((store, key, file)) = key {
            store.keep(key, &file.name, &out[..n]);
        }
        Ok(n)
    }

    /// The bytes as they are stored.
    fn have(&self, read: &Read, out: &mut [u8]) -> Result<(), Wrong> {
        match read.from {
            Source::File(file, at) => {
                let began = Instant::now();
                file.read(at, out).map_err(|e| Wrong::Gone(e.to_string()))?;
                self.counts.reading.fetch_add(began.elapsed().as_micros() as u64, Relaxed);
            }
            // SAFETY: the engine's memory, which has as many bytes until the read has landed.
            Source::Memory(at) => out.copy_from_slice(unsafe { std::slice::from_raw_parts(at as *const u8, out.len()) }),
        }
        Ok(())
    }
}

/// A read went wrong.
fn said(read: &Read, why: &str) {
    static SAID: AtomicU64 = AtomicU64::new(0);
    if SAID.fetch_add(1, Relaxed) < 32 {
        let from = match read.from {
            Source::File(file, at) => format!("{} at {at:#x}", file.name),
            Source::Memory(at) => format!("memory at {at:#x}"),
        };
        tracing::error!("files: {} bytes of {from} ({:?}, {} unpacked) cannot be read: {why}", read.stored, read.packing, read.bytes);
    }
}

fn reads() -> &'static Reads {
    READS.get().expect("the threads are there before the game")
}

/// Begins with these, when their turn comes.
pub(super) fn start(lane: usize, all: Vec<Underway>) {
    reads().start(lane, all);
}

/// Does these, comes back when all of them are done, and says whether all of them worked.
pub(super) fn now(all: Vec<Read>) -> bool {
    thread_local! {
        static ROOM: std::cell::RefCell<Room> = std::cell::RefCell::default();
    }
    /// So many whoever asks does alone: the threads would not have woken up sooner.
    const ALONE: usize = 2;
    let left = Arc::new(Left::default());
    left.add(all.len());
    let mut all: Vec<Underway> = all.into_iter().map(|read| Underway::new(read, left.clone())).collect();
    let mine = if all.len() <= ALONE { std::mem::take(&mut all) } else { Vec::new() };
    if !all.is_empty() {
        left.ask();
        start(URGENT, all);
    }
    for read in mine {
        ROOM.with_borrow_mut(|room| reads().finish(read, room, None));
    }
    left.wait();
    left.failed.load(SeqCst) == 0
}

/// Whether something is being read into these bytes.
pub(super) fn into(at: usize, bytes: usize) -> bool {
    READS.get().is_some_and(|reads| lock(&reads.places).any_in(at, bytes))
}

/// How it goes, for the log.
pub(super) fn line() -> String {
    let Some(reads) = READS.get() else { return "files: none yet".into() };
    let take = |count: &AtomicU64| count.swap(0, Relaxed);
    let (counts, mb) = (&reads.counts, |bytes: u64| bytes as f64 / (1 << 20) as f64);
    let waiting: usize = lock(&reads.lanes).waiting.iter().map(VecDeque::len).sum();
    format!(
        "files: {} reads, {:.1} MiB to {:.1} MiB, {} textures as they were kept, {}; {} ms reading, {} ms unpacking, {} ms the longest wait, {waiting} waiting, {} tried again, {} failed; {}; \
         urgent={} soon={} background={} urgent_queue_max_us={} soon_queue_max_us={} background_queue_max_us={} caller_wait_max_us={} \
         prefetch_max_us={} to_decode_max_us={} zlib_max_us={} bcpack_max_us={} {}",
        take(&counts.reads),
        mb(take(&counts.stored)),
        mb(take(&counts.bytes)),
        take(&counts.kept),
        reads.warm.line(),
        take(&counts.reading) / 1000,
        take(&counts.unpacking) / 1000,
        take(&counts.waited) / 1000,
        super::files::AGAIN.load(Relaxed),
        take(&counts.failed),
        reads.store.as_ref().map_or_else(|| "nothing is kept".into(), Store::line),
        take(&counts.started[URGENT]), take(&counts.started[SOON]), take(&counts.started[SOMETIME]),
        take(&counts.queue_us[URGENT]), take(&counts.queue_us[SOON]), take(&counts.queue_us[SOMETIME]),
        take(&counts.blocked), take(&counts.prefetch_us), take(&counts.to_decode_us), take(&counts.zlib_us), take(&counts.bcpack_us), shield::line(),
    )
}

/// Starts the threads.
pub(super) fn install(threads: usize, store: Option<Store>) -> Result<(), String> {
    let logical = std::thread::available_parallelism().map_or(0, usize::from);
    let frame_threads = crate::engine::placement::frame_threads();
    let scale = enabled("VCRR_PC_READS_SCALE");
    let shield = ReaderShield::new(logical, frame_threads, scale, std::env::var("VCRR_DSTORAGE_SHIELD").ok().as_deref());
    if READS.set(Reads::new(store, shield)).is_err() {
        return Err("the threads that read are there already".into());
    }
    let workers = workers(threads, logical, scale, std::env::var("VCRR_PC_READ_WORKERS").ok().as_deref());
    let config = reads();
    let background = background(workers, enabled("VCRR_PC_FILES_OPT2"));
    lock(&config.lanes).most = background;
    tracing::info!(
        workers, logical, base = threads, frame_threads, scale, background,
        batch = config.group, rebase = lock(&config.lanes).rebase, lazy_places = config.lazy_places, prefetch_guard = config.guard, unpin = config.unpin,
        shield = !matches!(shield, ReaderShield::Late { .. }), "files: the threads that read for a waiting frame are {}",
        match shield {
            ReaderShield::Full => "lifted",
            ReaderShield::UrgentMips => "lifted for urgent textures on reader 0 or for late reads",
            ReaderShield::Late { .. } => "lifted only for what is late",
        }
    );
    for i in 0..workers {
        std::thread::Builder::new()
            .name(format!("pc-reads-{i}"))
            .spawn(move || reads().work(i))
            .map_err(|e| format!("a thread that reads files: {e}"))?;
    }
    if reads().store.is_some() {
        std::thread::Builder::new()
            .name("pc-kept".into())
            .spawn(|| reads().store.as_ref().map(Store::work))
            .map_err(|e| format!("the thread that keeps textures: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "reads_tests.rs"]
mod tests;

#[cfg(test)]
mod burst_tests {
    use super::*;

    #[test]
    fn growth_within_the_scratch_limit_survives_tidy() {
        let mut room = Room::default();
        let mib = 1 << 20;
        for bytes in [9 * mib, 10 * mib] {
            part(&mut room.packed, bytes, || panic!("unexpected allocation failure")).unwrap();
            room.tidy();
        }
        if pool_opt() {
            assert_eq!(room.packed.len(), 10 * mib);
            let at = room.packed.as_ptr();
            part(&mut room.packed, Room::KEPT, || panic!("already reserved")).unwrap();
            assert_eq!(room.packed.as_ptr(), at);
        }
        part(&mut room.packed, Room::KEPT + 1, || panic!("unexpected allocation failure")).unwrap();
        room.tidy();
        assert_eq!(room.packed.capacity(), 0);
    }

    fn piece(left: &Arc<Left>, number: u64) -> Underway {
        let read = Read { from: Source::Memory(0), stored: 0, packing: Packing::None, to: 0, bytes: 0 };
        Underway { number, ..Underway::new(read, left.clone()) }
    }

    #[test]
    fn both_inflate_paths_cache_only_verified_bytes_and_leave_the_tail_alone() {
        use super::super::files::tests::stream;
        let plain = vec![0x5a; 5000];
        let packed = stream(&plain);
        let mut reads = Reads::new(None, ReaderShield::Late { large: false });
        let mut room = Room::default();
        for uninit in [false, true] {
            reads.warm = Warm::new(1 << 20);
            reads.warm.uninit = uninit;
            let read = Read { from: Source::Memory(packed.as_ptr() as usize), stored: packed.len() as u32, packing: Packing::Stream, to: 0, bytes: 8192 };
            let mut out = [0xaa; 8192];
            let bad = Read { stored: read.stored - 1, ..read };
            assert!(reads.unpacked(&bad, &mut out, &mut room, Instant::now()).is_err());
            assert!(!reads.warm.has(&reads.streamed(&bad).unwrap()));
            assert_eq!(out, [0xaa; 8192]);
            for _ in 0..2 {
                out.fill(0xaa);
                assert_eq!(reads.unpacked(&read, &mut out, &mut room, Instant::now()).ok(), Some(plain.len()));
                assert_eq!(&out[..plain.len()], plain);
                assert!(out[plain.len()..].iter().all(|b| *b == 0xaa));
                assert!(reads.warm.has(&reads.streamed(&read).unwrap()));
            }
        }
    }

    #[test]
    fn automatic_reader_counts_and_rollback() {
        for (logical, base, scaled, previous) in [
            (8, 2, 2, 2), (12, 3, 5, 3), (15, 3, 5, 3), (16, 4, 6, 4), (19, 4, 6, 4), (20, 5, 8, 8), (24, 6, 8, 8),
        ] {
            assert_eq!(workers(base, logical, true, None), scaled);
            assert_eq!(workers(base, logical, false, None), previous);
        }
        assert_eq!(workers(4, 0, true, None), 4); // Unknown topology.
        assert_eq!(workers(2, 1, true, None), 1);
        for logical in 2..=64 {
            assert!(workers(16, logical, true, None) <= logical / 2);
        }
    }

    #[test]
    fn explicit_reader_counts_win_with_or_without_scaling() {
        for scale in [true, false] {
            assert_eq!(workers(6, 64, scale, Some("0")), 6);
            assert_eq!(workers(4, 16, scale, Some(" 2 ")), 2);
            assert_eq!(workers(6, 32, scale, Some("500")), 16);
        }
        assert_eq!(workers(3, 12, true, Some("?")), 5);
    }

    #[test]
    fn urgent_textures_on_reader_zero_use_the_logical_cpu_count() {
        use shield::Lift::{No, Step};
        for (logical, frames) in [(8, 8), (11, 11), (12, 8), (12, 12), (16, 16), (20, 12), (24, 16)] {
            let shield = ReaderShield::new(logical, frames, true, None);
            let previous = ReaderShield::new(logical, frames, false, None);
            assert_eq!(shield.lift(0, true, true, Duration::ZERO), if logical >= 12 { Step } else { No });
            assert_eq!(ReaderShield::new(logical, frames, true, Some("off")).lift(0, true, true, Duration::ZERO), No);
            assert_eq!(previous.lift(0, true, true, Duration::ZERO), No);
            for policy in [shield, previous] {
                assert_eq!(policy.lift(1, true, true, Duration::ZERO), No);
                assert_eq!(policy.lift(0, true, false, Duration::ZERO), No);
                assert_eq!(policy.lift(0, false, true, Duration::ZERO), No);
                assert_eq!(policy.lift(0, true, false, Duration::from_millis(10)), Step);
                assert_eq!(policy.lift(0, false, false, Duration::from_millis(30)), Step);
            }
        }
    }

    #[test]
    fn shield_overrides_and_large_frame_masks_never_request_highest() {
        use shield::Lift::{No, Step};
        for scale in [true, false] {
            let off = ReaderShield::new(24, 16, scale, Some("0"));
            assert_eq!(off.lift(0, true, true, Duration::ZERO), No);
            assert_eq!(off.lift(0, true, true, Duration::from_millis(10)), Step);
            let large_off = ReaderShield::new(24, 24, scale, Some("off"));
            assert_eq!(large_off.lift(1, true, true, Duration::ZERO), No);
            assert_eq!(large_off.lift(1, true, true, Duration::from_millis(10)), Step);
            for policy in [ReaderShield::new(8, 8, scale, Some("1")), ReaderShield::new(24, 24, scale, None)] {
                assert_eq!(policy.lift(0, true, true, Duration::ZERO), Step);
                assert_eq!(policy.lift(1, false, true, Duration::ZERO), Step);
                assert_eq!(policy.lift(2, true, true, Duration::from_secs(1)), No);
            }
        }
    }

    #[test]
    fn an_urgent_texture_lifts_the_reader_one_step_only_while_reading() {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_NORMAL};

        std::thread::spawn(|| {
            // SAFETY: query the calling thread's own priority.
            let priority = || unsafe { GetThreadPriority(GetCurrentThread()) };
            for policy in [ReaderShield::UrgentMips, ReaderShield::Full] {
                let raised = shield::raise(policy.lift(0, true, true, Duration::ZERO));
                assert_eq!(priority(), THREAD_PRIORITY_ABOVE_NORMAL);
                drop(raised);
                assert_eq!(priority(), THREAD_PRIORITY_NORMAL);
            }
        }).join().unwrap();
    }

    #[test]
    fn idle_debt_cannot_delay_the_next_turn() {
        let left = Arc::new(Left::default());
        for rebase in [false, true] {
            let mut lanes = Lanes { rebase, ..Default::default() };
            lanes.add(URGENT, (0..100).map(|i| piece(&left, i)));
            while lanes.next().is_some() {}
            lanes.add(SOMETIME, (0..10).map(|i| piece(&left, i)));
            lanes.add(URGENT, std::iter::once(piece(&left, 100)));
            assert!(lanes.behind(SOMETIME, true).is_none());
            assert!(lanes.behind(SOMETIME, false).is_some());
            assert_eq!(lanes.next().unwrap().lane, if rebase { URGENT } else { SOMETIME });
        }
    }

    /// While urgent reads keep coming one thread stays free for the next of them; else all of them do what is wanted sometime.
    #[test]
    fn background_reads_leave_a_thread_free_while_urgent_ones_come() {
        assert_eq!([1, 2, 3, 6].map(|n| background(n, true)), [None, None, Some(2), Some(5)]);
        assert_eq!(background(6, false), None);
        let left = Arc::new(Left::default());
        let lane = |lanes: &mut Lanes| lanes.next().map(|n| n.lane);
        let mut lanes = Lanes { most: Some(2), ..Default::default() };
        // Nothing urgent came yet, as while the game loads.
        lanes.add(SOMETIME, (0..12).map(|i| piece(&left, i)));
        for _ in 0..4 {
            assert_eq!(lane(&mut lanes), Some(SOMETIME));
            assert!(lanes.spare());
        }
        for urgent in [URGENT, SOON] {
            lanes.add(urgent, std::iter::once(piece(&left, 20)));
            assert!(!lanes.spare());
            assert_eq!(lane(&mut lanes), Some(urgent));
            assert_eq!(lane(&mut lanes), None);
            // The next one finds a thread.
            lanes.add(urgent, std::iter::once(piece(&left, 21)));
            assert_eq!(lane(&mut lanes), Some(urgent));
        }
        lanes.over(URGENT);
        assert_eq!((lane(&mut lanes), lanes.sometime), (None, 4));
        for _ in 0..3 {
            lanes.over(SOMETIME);
        }
        assert!(lanes.spare());
        assert_eq!((lane(&mut lanes), lanes.spare(), lane(&mut lanes)), (Some(SOMETIME), false, None));
        // None of the urgent ones for a while: whoever comes back wakes the one that sleeps.
        lanes.pressed = Instant::now().checked_sub(Lanes::PRESSED);
        assert!(lanes.spare());
        assert_eq!(lane(&mut lanes), Some(SOMETIME));
        // Without a limit nothing is held back or counted against anybody.
        let mut lanes = Lanes::default();
        lanes.add(SOMETIME, (0..4).map(|i| piece(&left, i)));
        lanes.add(URGENT, std::iter::once(piece(&left, 9)));
        assert_eq!(std::iter::from_fn(|| lane(&mut lanes)).count(), 5);
        assert!(!lanes.spare());
    }

    /// Threads that found nothing they may begin are not forgotten: all that is asked for lands, whatever comes in between.
    #[test]
    fn everything_lands_with_a_thread_kept_free() {
        let mut reads = Reads::new(None, ReaderShield::Late { large: false });
        reads.lanes.get_mut().unwrap().most = Some(2);
        let reads: &'static Reads = Box::leak(Box::new(reads));
        for i in 0..3 {
            std::thread::spawn(move || reads.work(i));
        }
        let from = vec![7u8; 64 << 10];
        for round in 0..200 {
            let mut out = vec![0u8; 24 * from.len()];
            let left = Arc::new(Left::default());
            left.add(24);
            for (n, to) in out.chunks_mut(from.len()).enumerate() {
                let bytes = from.len() as u32;
                let read = Read { from: Source::Memory(from.as_ptr() as usize), stored: bytes, packing: Packing::None, to: to.as_mut_ptr() as usize, bytes };
                let lane = if n % 8 == round % 8 { URGENT } else { SOMETIME };
                reads.start(lane, vec![Underway::new(read, left.clone())]);
            }
            left.wait();
            assert!(out.iter().all(|&b| b == 7), "round {round}");
        }
    }

    #[test]
    fn batch_heads_preserve_barrier_order_and_fifo_relief() {
        let lefts: Vec<_> = (0..5).map(|_| Arc::new(Left::default())).collect();
        let mut reference = Lanes::default();
        let mut grouped = Lanes::default();
        let mut batch = Vec::new();
        for (i, which) in [0, 1, 2, 0, 3, 4, 2].into_iter().enumerate() {
            for n in 0..64 {
                batch.push(piece(&lefts[which], (i * 64 + n) as u64));
                lefts[which].add(1);
            }
        }
        reference.add(URGENT, batch.iter().map(|u| piece(&u.left, u.number)));
        group(&mut batch);
        grouped.add(URGENT, batch.into_iter());
        for i in [3, 1, 0, 4] {
            lefts[i].ask();
        }
        while let Some(next) = reference.next() {
            assert_eq!(grouped.next().unwrap().number, next.number);
            next.left.one_less(true);
        }
        assert!(grouped.next().is_none());
        assert!(lefts.iter().all(|left| left.none()));
    }

    /// Sixteen waves through a 12 MiB ring. With VCRR_INFLATE_CACHE_MB=0 all 192 MiB
    /// go through file reads and zlib. With the cache on, later waves can hit it.
    #[test]
    fn camera_burst_lands_every_piece() {
        use super::super::files::tests::{Folder, stream, threads};

        threads();
        const PIECES: usize = 192;
        const BYTES: usize = 64 << 10;
        let folder = Folder::new("camera-burst");
        let mut file_bytes = Vec::new();
        for i in 0..PIECES {
            file_bytes.extend(stream(&vec![i as u8; BYTES]));
        }
        let stored = file_bytes.len() / PIECES;
        let file = folder.file("burst.bin", &file_bytes).file();
        drop(file_bytes);
        let mut out = vec![0u8; PIECES * BYTES];
        for wave in 0..16 {
            let mut lefts = Vec::new();
            out.fill(255);
            for (lane, chunk) in [SOMETIME, SOON, URGENT].into_iter().zip(out.chunks_mut(PIECES / 3 * BYTES)) {
                let left = Arc::new(Left::default());
                let batch: Vec<_> = chunk.chunks_mut(BYTES).enumerate().map(|(i, dst)| {
                    let index = ((SOMETIME - lane) * (PIECES / 3) + i + wave) % PIECES;
                    let read = Read {
                        from: Source::File(file, (index * stored) as u64), stored: stored as u32,
                        packing: Packing::Stream, to: dst.as_mut_ptr() as usize, bytes: BYTES as u32,
                    };
                    Underway::new(read, left.clone())
                }).collect();
                left.add(batch.len());
                start(lane, batch);
                lefts.push(left);
            }
            for left in lefts.iter().rev() {
                left.ask();
                left.wait();
            }
            assert!(lefts.iter().all(|left| left.failed.load(SeqCst) == 0));
            for (i, piece) in out.chunks(BYTES).enumerate() {
                assert!(piece == [((i + wave) % PIECES) as u8; BYTES], "wave {wave}, piece {i}");
            }
        }
        println!("{}", line());
    }
}
