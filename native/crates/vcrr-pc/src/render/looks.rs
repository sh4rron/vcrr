//! What every thread did while a long frame went on (`docs/PC_RENDER.md`, "Long frames"): only with `VCRR_PC_RENDER_LOOKS=1`.
//!
//! What the engine itself is slow with no sum of ours shows. So a thread looks at each of the process's threads every few milliseconds: where it is, and who
//! called. For that a thread is stopped for some microseconds, but only if it has worked since the last look: else it is where it was. Only when the
//! picture was late does the log hear of the looks at its frame, for all of it. (They began when it was late before: by then what had held it up was over
//! more often than not, and all were at work again.) Every few seconds a usual frame is told of too, to compare with. The log has every stack once, with a
//! number, and of each look the numbers.
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use vcrr_loader::Thread;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};

use super::{frames, slow};

/// Between two looks at the same frame.
const EVERY: Duration = Duration::from_millis(8);
/// Of one frame at the most.
const LOOKS: usize = 16;
/// A thread that has worked for fewer cycles since it was looked at is where it was. (Being stopped costs it some as well.)
const WORKED: u64 = 60_000;
/// How often it tells of a usual frame.
const COMPARED: Duration = Duration::from_secs(3);
/// The list of the threads is made anew after so long, and long frames are told of no more often than [`FRAMES`] in that time.
const LISTED: Duration = Duration::from_secs(5);
const FRAMES: u32 = 6;
/// Stacks that get a number; what comes after that has 0.
const STACKS: usize = 40_000;

/// Starts it, if it is asked for.
pub(super) fn start() -> std::io::Result<()> {
    if !std::env::var("VCRR_PC_RENDER_LOOKS").is_ok_and(|v| v.trim() == "1") {
        return Ok(());
    }
    let work = || {
        // (It has to run just when nobody gets to run.)
        // SAFETY: this thread.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
        tracing::info!("long frames: all threads are looked at, and told of when one was");
        slow::time_calls();
        Looks::default().work()
    };
    std::thread::Builder::new().name("pc-looks".into()).spawn(work).map(drop)
}

#[derive(Default)]
struct Looks {
    threads: Vec<Thread>,
    named: HashSet<u32>,
    /// Where each was when it was last looked at, and how much it had worked by then.
    last: HashMap<u32, (u64, Stack)>,
    /// Every stack met so far, and its number (from 1).
    known: HashMap<Vec<u64>, usize>,
    /// Those the log has not heard of.
    new: Vec<(usize, Vec<u64>)>,
}

type Stack = Arc<Vec<u64>>;
/// Each thread's number and its stack.
type Look = Vec<(u32, Stack)>;

impl Looks {
    fn work(mut self) {
        let (mut listed, mut left, mut compared) = (None::<Instant>, 0, Instant::now());
        // Where the next frame begins, if that was seen.
        let mut begins = None;
        loop {
            let usual = frames::usual();
            if !frames::world_drawn() || usual.is_zero() {
                std::thread::sleep(Duration::from_millis(300));
                begins = None;
                continue;
            }
            if listed.is_none_or(|at| at.elapsed() >= LISTED) {
                (listed, left, begins) = (Some(Instant::now()), FRAMES, None);
                self.list();
            }
            // (Where a frame begins is only known when the one before is shown.)
            let Some(shown) = begins.take().or_else(|| frames::next(frames::so_far(), Duration::from_secs(1))) else { continue };
            let (began, mut looks) = (Instant::now(), Vec::with_capacity(LOOKS));
            let next = loop {
                let next = frames::next(shown, EVERY);
                if next.is_some() || looks.len() == LOOKS {
                    break next;
                }
                looks.push((began.elapsed(), self.look()));
            };
            if next.is_none() || began.elapsed() > slow::late(usual) {
                if left > 0 {
                    left -= 1;
                    self.told(&format!("the long frame {}", shown + 1), &looks);
                }
            } else if compared.elapsed() >= COMPARED {
                compared = Instant::now();
                self.told(&format!("a usual frame, {},", shown + 1), &looks);
            }
            // (Not if telling took longer than the next one.)
            begins = next.filter(|&n| n == frames::so_far());
        }
    }

    fn list(&mut self) {
        self.last.clear();
        self.threads = Thread::others();
        for t in &self.threads {
            if self.named.insert(t.id()) {
                tracing::info!("looks: thread {} \"{}\"", t.id(), t.name());
            }
        }
    }

    fn look(&mut self) -> Look {
        let (mut look, mut frames) = (Vec::with_capacity(self.threads.len()), Vec::new());
        for t in &self.threads {
            if let Some((cycles, stack)) = self.last.get(&t.id())
                && t.cycles().saturating_sub(*cycles) < WORKED
            {
                look.push((t.id(), stack.clone()));
                continue;
            }
            t.stack(&mut frames);
            if frames.is_empty() {
                self.last.remove(&t.id());
                continue;
            }
            let stack = Arc::new(frames.clone());
            self.last.insert(t.id(), (t.cycles(), stack.clone()));
            look.push((t.id(), stack));
        }
        look
    }

    /// The number of a stack.
    fn number(&mut self, stack: &[u64]) -> usize {
        let mut stack = stack.to_vec();
        // (Where in it matters less than which function it is, and would make a new stack of every look.)
        if let Some(first) = stack.first_mut() {
            *first = Thread::function(*first);
        }
        match self.known.get(&stack) {
            Some(&n) => n,
            None if self.known.len() >= STACKS => 0,
            None => {
                let n = self.known.len() + 1;
                self.known.insert(stack.clone(), n);
                self.new.push((n, stack));
                n
            }
        }
    }

    fn told(&mut self, what: &str, looks: &[(Duration, Look)]) {
        let lines: Vec<_> = looks.iter().map(|(at, look)| line(what, *at, &look.iter().map(|(t, s)| (*t, self.number(s))).collect::<Vec<_>>())).collect();
        for (n, frames) in self.new.drain(..) {
            let places: Vec<_> = frames.iter().map(|&pc| vcrr_loader::locate(pc as usize)).collect();
            tracing::info!("looks: stack {n}: {}", places.join(" < "));
        }
        lines.iter().for_each(|line| tracing::info!("looks: {line}"));
    }
}

fn line(what: &str, at: Duration, look: &[(u32, usize)]) -> String {
    let mut line = format!("{what} after {:.1} ms:", at.as_secs_f64() * 1000.0);
    for (thread, stack) in look {
        let _ = write!(line, " {thread}:{stack}");
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_that_stands_still_keeps_its_number() {
        let (go_on, waits) = std::sync::mpsc::channel::<()>();
        let one = std::thread::Builder::new().name("stands still".into()).spawn(move || waits.recv().is_err()).unwrap();
        let mut looks = Looks::default();
        looks.list();
        let id = looks.threads.iter().find(|t| t.name() == "stands still").expect("it is among them").id();
        let mut number = || looks.look().into_iter().find(|l| l.0 == id).map(|l| looks.number(&l.1));
        // (Until it has got into its wait.)
        let mut last = number();
        while { std::thread::sleep(Duration::from_millis(5)); let now = number(); let moves = now != last; last = now; moves } {}
        assert!(last.is_some_and(|n| n > 0));
        assert_eq!(number(), last);
        assert!(looks.new.iter().any(|(n, frames)| Some(*n) == last && frames.len() > 2));
        looks.told("a test", &[]);
        assert!(looks.new.is_empty(), "each is told once");
        drop(go_on);
        assert!(one.join().unwrap());
        looks.list();
        assert!(!looks.look().iter().any(|l| l.0 == id), "it is gone");
        assert_eq!(line("the long frame 7", Duration::from_micros(30_250), &[(12, 3), (13, 1)]), "the long frame 7 after 30.2 ms: 12:3 13:1");
    }
}
