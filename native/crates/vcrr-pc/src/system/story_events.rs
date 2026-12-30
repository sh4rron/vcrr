//! Tells a mod of the story's saves: which one the game loaded, and which one it wrote ("Saves" in docs/PC_SYSTEM.md). By albiiced, for mods that keep
//! something of their own beside a save.
//!
//! The mod hears the slot, the number of its version and 16 bytes of the hash of the story's data, never the data or where they lie. It hears of a save
//! only once that is on disk as a whole, and of a load once the game has the data. A write or a load that failed is not told.
//!
//! No save depends on the mod. Its function is called by a thread that does nothing else (what it missed when it registers, by its own), one call after
//! the other and with no lock of ours held: if it is slow, never comes back or asks for something here itself, the game goes on loading and saving, and
//! if it ends the process, what it was told of is on disk. Without a mod nothing is hashed, and that thread does not exist.
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::thread::ThreadId;
use std::time::Duration;

use super::tasks::lock;

/// What happened ([`LOADED`], [`COMMITTED`]), the slot's number, its version, and the first two eights of the hash (BLAKE3) of the story's data.
pub type Listener = extern "system" fn(u32, u32, u64, u64, u64);

const LOADED: u32 = 1;
const COMMITTED: u32 = 2;

/// The part of a slot with the story in it, and how long it is at least.
const PART: &str = "Save Game Data";
const LEAST: usize = 65536;

/// A version of one of the story's slots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Of {
    slot: u32,
    number: u64,
}

impl Of {
    /// `None`: the part `part` with `len` bytes of the slot `name` is not the story.
    pub(super) fn story(name: &str, number: u64, part: &str, len: usize) -> Option<Of> {
        let slot = name.strip_prefix("SARC").filter(|n| n.len() == 4 && n.bytes().all(|c| c.is_ascii_digit()))?;
        (part == PART && len >= LEAST && number != 0).then_some(Of { slot: slot.parse().ok()?, number })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Revision {
    of: Of,
    hash: [u64; 2],
}

impl Revision {
    fn new(of: Of, data: &[u8]) -> Revision {
        let hash = blake3::hash(data);
        let (eights, _) = hash.as_bytes().as_chunks::<8>();
        Revision { of, hash: [eights[0], eights[1]].map(u64::from_le_bytes) }
    }

    fn tell(self, what: u32, listener: Listener) {
        listener(what, self.of.slot, self.of.number, self.hash[0], self.hash[1]);
    }
}

/// The story the game loaded last, for a mod that registers later. (Its bytes are kept as they are: only a mod is worth the hash.)
enum Last {
    Nothing,
    Data(Of, Vec<u8>),
    Known(Revision),
}

struct State {
    listener: Option<Listener>,
    last: Last,
    /// What the mod was not told yet.
    news: VecDeque<(u32, Revision)>,
    /// Who is in the mod's function just now.
    inside: Option<ThreadId>,
    /// The thread that tells is there.
    teller: bool,
}

struct Channel {
    state: Mutex<State>,
    changed: Condvar,
}

static CHANNEL: Channel = Channel::new();

impl Channel {
    const fn new() -> Channel {
        let state = State { listener: None, last: Last::Nothing, news: VecDeque::new(), inside: None, teller: false };
        Channel { state: Mutex::new(state), changed: Condvar::new() }
    }

    /// Calls the mod without the lock. Nobody else is inside.
    fn call<'a>(&'a self, mut state: MutexGuard<'a, State>, listener: Listener, (what, revision): (u32, Revision)) -> MutexGuard<'a, State> {
        state.inside = Some(std::thread::current().id());
        drop(state);
        revision.tell(what, listener);
        let mut state = lock(&self.state);
        state.inside = None;
        self.changed.notify_all();
        state
    }

    fn work(&self) {
        let mut state = lock(&self.state);
        loop {
            state = match state.listener {
                Some(listener) if state.inside.is_none() && !state.news.is_empty() => {
                    let next = state.news.pop_front().expect("there is one");
                    self.call(state, listener, next)
                }
                _ => self.changed.wait(state).unwrap_or_else(|e| e.into_inner()),
            }
        }
    }

    fn register(&'static self, listener: Listener) -> bool {
        let mut state = lock(&self.state);
        if state.listener.is_some() {
            return false;
        }
        if !state.teller {
            if let Err(e) = std::thread::Builder::new().name("pc-story-events".into()).spawn(|| self.work()) {
                tracing::warn!("saves: no thread to tell a mod of the story's saves: {e}");
                return false;
            }
            state.teller = true;
        }
        state.listener = Some(listener);
        let last = match std::mem::replace(&mut state.last, Last::Nothing) {
            Last::Nothing => return true,
            Last::Data(of, data) => Revision::new(of, &data),
            Last::Known(last) => last,
        };
        state.last = Last::Known(last);
        if state.inside.is_none() {
            drop(self.call(state, listener, (LOADED, last)));
        } else {
            // (It registers in the middle of a call: one after the other.)
            state.news.push_back((LOADED, last));
        }
        true
    }

    /// Nobody is in its function any more when this comes back, but for who asks from inside it.
    fn unregister(&self, listener: Listener) -> bool {
        let mut state = lock(&self.state);
        if !state.listener.is_some_and(|l| std::ptr::fn_addr_eq(l, listener)) {
            return false;
        }
        state.listener = None;
        state.news.clear();
        self.changed.notify_all();
        let me = std::thread::current().id();
        drop(self.changed.wait_while(state, |s| s.inside.is_some_and(|who| who != me)));
        true
    }

    fn subscribe(&'static self, listener: Listener, mode: u32) -> bool {
        match mode {
            0 => self.unregister(listener),
            1 => self.register(listener),
            _ => false,
        }
    }

    fn loaded(&self, of: Of, data: Vec<u8>) {
        let mut state = lock(&self.state);
        if state.listener.is_none() {
            state.last = Last::Data(of, data);
            return;
        }
        drop(state);
        let now = Revision::new(of, &data);
        let mut state = lock(&self.state);
        state.last = Last::Known(now);
        self.news(state, (LOADED, now));
    }

    fn committed(&self, of: Of, data: &[u8]) {
        if lock(&self.state).listener.is_none() {
            return;
        }
        let now = Revision::new(of, data);
        self.news(lock(&self.state), (COMMITTED, now));
    }

    fn news(&self, mut state: MutexGuard<'_, State>, what: (u32, Revision)) {
        if state.listener.is_some() {
            state.news.push_back(what);
            self.changed.notify_all();
        }
    }

    /// Waits until the mod was told of everything, `at_most` so long.
    fn settle(&self, at_most: Duration) -> bool {
        let to_come = |s: &mut State| s.listener.is_some() && (s.inside.is_some() || !s.news.is_empty());
        let (mut state, _) = self.changed.wait_timeout_while(lock(&self.state), at_most, to_come).unwrap_or_else(|e| e.into_inner());
        !to_come(&mut state)
    }
}

/// Registers a mod's function (`mode` 1; it hears at once what the game loaded last) or takes it back (0). One at a time. 1: done.
pub fn subscribe(listener: Option<Listener>, mode: u32) -> u32 {
    listener.is_some_and(|listener| CHANNEL.subscribe(listener, mode)).into()
}

/// The game has this story.
pub(super) fn loaded(of: Of, data: Vec<u8>) {
    CHANNEL.loaded(of, data);
}

/// This story is on disk as a whole.
pub(super) fn committed(of: Of, data: &[u8]) {
    CHANNEL.committed(of, data);
}

/// Before the process ends: the mod hears of the last save, if it takes no longer than this.
pub(super) fn settle(at_most: Duration) {
    if !CHANNEL.settle(at_most) {
        tracing::warn!("saves: a mod has not been told of every save (it is still at the one before)");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Instant;

    const SOON: Duration = Duration::from_secs(20);

    fn of(slot: u32, number: u64) -> Of {
        Of { slot, number }
    }

    /// A channel, as many as there are tests.
    fn channel() -> &'static Channel {
        Box::leak(Box::new(Channel::new()))
    }

    #[test]
    fn only_the_storys_data_count() {
        for bad in ["Player", "SARC00000", "SARC-123", "SARC00a0", "SARC000", "GA812"] {
            assert_eq!(Of::story(bad, 2, PART, LEAST), None);
        }
        assert_eq!(Of::story("SARC0015", 2, "Save Game Header", LEAST), None);
        assert_eq!(Of::story("SARC0015", 2, PART, LEAST - 1), None);
        assert_eq!(Of::story("SARC0015", 0, PART, LEAST), None);
        assert_eq!(Of::story("SARC0015", 2, PART, LEAST), Some(of(15, 2)));
        assert_ne!(Revision::new(of(15, 2), &[3; LEAST]), Revision::new(of(15, 2), &[5; LEAST]));
    }

    #[test]
    fn who_registers_late_hears_of_the_last_load_only() {
        static HEARD: Mutex<Vec<(u32, u32, u64, [u64; 2])>> = Mutex::new(Vec::new());
        extern "system" fn hear(what: u32, slot: u32, number: u64, a: u64, b: u64) {
            lock(&HEARD).push((what, slot, number, [a, b]));
        }
        extern "system" fn other(_: u32, _: u32, _: u64, _: u64, _: u64) {}
        let c = channel();
        c.loaded(of(1, 3), vec![1; LEAST]);
        c.loaded(of(1, 4), vec![2; LEAST]);
        c.committed(of(2, 4), &[2; LEAST]);
        assert!(!lock(&c.state).teller && matches!(lock(&c.state).last, Last::Data(..)), "nobody listens: no thread, nothing hashed");
        assert!(!c.subscribe(hear, 0) && !c.subscribe(hear, 2));
        assert!(c.subscribe(hear, 1));
        let hash = |byte: u8| Revision::new(of(0, 0), &vec![byte; LEAST]).hash;
        assert_eq!(*lock(&HEARD), [(LOADED, 1, 4, hash(2))], "before it goes on");
        assert!(!c.subscribe(hear, 1) && !c.subscribe(other, 1) && !c.subscribe(other, 0), "one at a time");
        c.committed(of(15, 4), &[7; LEAST]);
        c.loaded(of(15, 4), vec![7; LEAST]);
        assert!(c.settle(SOON));
        assert!(c.subscribe(hear, 0));
        c.loaded(of(1, 9), vec![9; LEAST]);
        c.committed(of(1, 10), &[9; LEAST]);
        assert_eq!(lock(&HEARD).split_off(1), [(COMMITTED, 15, 4, hash(7)), (LOADED, 15, 4, hash(7))]);
        // Again, as if it had been loaded anew.
        assert!(c.subscribe(hear, 1) && c.subscribe(hear, 0));
        assert_eq!(lock(&HEARD).split_off(1), [(LOADED, 1, 9, hash(9))]);
    }

    /// One that does not come back holds nobody up but itself, and whoever takes it back waits for it.
    #[test]
    fn a_slow_mod_holds_up_nobody() {
        static GATE: Mutex<Option<mpsc::Receiver<()>>> = Mutex::new(None);
        static HEARD: Mutex<Vec<u64>> = Mutex::new(Vec::new());
        extern "system" fn slow(_: u32, _: u32, number: u64, _: u64, _: u64) {
            lock(&HEARD).push(number);
            if number == 1 {
                let gate = lock(&GATE).take().expect("the first");
                let _ = gate.recv_timeout(SOON);
            }
        }
        let (open, gate) = mpsc::channel();
        *lock(&GATE) = Some(gate);
        let c = channel();
        assert!(c.subscribe(slow, 1));
        let began = Instant::now();
        for n in 1..=50 {
            c.committed(of(1, n), &[1; LEAST]);
            c.loaded(of(1, n), vec![1; LEAST]);
        }
        assert!(!c.settle(Duration::from_millis(50)), "it is still at the first");
        assert!(began.elapsed() < SOON / 2);
        std::thread::scope(|s| {
            let gone = s.spawn(|| c.subscribe(slow, 0));
            std::thread::sleep(Duration::from_millis(50));
            assert!(!gone.is_finished(), "its code is still in use");
            open.send(()).unwrap();
            assert!(gone.join().unwrap());
        });
        assert_eq!(*lock(&HEARD), [1], "nothing after it was taken back");
    }

    /// A mod may ask for anything here from inside its function.
    #[test]
    fn a_mod_may_call_back() {
        static C: Channel = Channel::new();
        static HEARD: Mutex<Vec<(u32, u64)>> = Mutex::new(Vec::new());
        extern "system" fn hear(what: u32, _: u32, number: u64, _: u64, _: u64) {
            lock(&HEARD).push((what, number));
            match number {
                1 => assert!(!C.subscribe(hear, 1)),
                2 => C.committed(of(1, 3), &[1; LEAST]),
                3 => C.loaded(of(1, 4), vec![1; LEAST]),
                4 if lock(&HEARD).len() == 4 => assert!(C.subscribe(hear, 0) && C.subscribe(hear, 1)),
                _ => {}
            }
        }
        C.loaded(of(1, 1), vec![1; LEAST]);
        assert!(C.subscribe(hear, 1));
        C.committed(of(1, 2), &[1; LEAST]);
        let began = Instant::now();
        while lock(&HEARD).len() < 5 && began.elapsed() < SOON {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(C.settle(SOON) && C.subscribe(hear, 0));
        assert_eq!(*lock(&HEARD), [(LOADED, 1), (COMMITTED, 2), (COMMITTED, 3), (LOADED, 4), (LOADED, 4)]);
    }
}
