//! The notice of an unlocked trophy: what it looks like at each moment is `vcrr-overlay`'s ([`Show`]), so that it is the same in both ways to run the
//! game; here is when it is painted, and where it lies.
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use vcrr_overlay::overlay::trophy::{self, Look, Show};
pub(crate) use trophy::Notice;

use super::{Event, Pane, lock, tell};

/// How often it is painted while it moves.
const MOVES: Duration = Duration::from_millis(8);
/// So many may wait; what comes then is only in the log.
const MOST: usize = 16;

/// What is done as one appears: its sound.
type With = Box<dyn FnOnce() + Send>;

static WAITING: Mutex<VecDeque<(Notice, With)>> = Mutex::new(VecDeque::new());

/// Shows it as soon as those before it have been seen, and does `with` then. From any thread; it does not wait.
pub(crate) fn show(notice: Notice, with: impl FnOnce() + Send + 'static) {
    tracing::info!("trophy: {}: {}, {} {}", notice.heading, notice.name, notice.worth, notice.unit);
    let mut waiting = lock(&WAITING);
    if waiting.len() < MOST {
        waiting.push_back((notice, Box::new(with)));
        drop(waiting);
        tell(Event::Changed);
    }
}

struct Seen {
    show: Show,
    /// The seconds it has been seen for, and when that was counted last.
    t: f32,
    last: Instant,
    /// What is painted stands until something moves again.
    stands: bool,
}

/// The one that is seen.
#[derive(Default)]
pub(super) struct Trophies {
    now: Option<Seen>,
    pane: Option<Arc<Pane>>,
}

impl Trophies {
    /// How soon it wants to be looked at again.
    pub(super) fn soon(&self) -> Option<Duration> {
        self.now.as_ref().map(|seen| match Show::still(seen.t) {
            Some(until) if seen.stands => Duration::from_secs_f32((until - seen.t).max(0.001)),
            _ => MOVES,
        })
    }

    /// Goes on with it, for a picture of this size; `behind`: the menu is open, and it waits. Whether it looks any different now.
    pub(super) fn turn(&mut self, picture: [u32; 2], behind: bool, now: Instant) -> bool {
        // (Without a picture nobody would see it.)
        if picture[0] == 0 {
            return false;
        }
        if self.now.is_none() && !behind {
            let next = lock(&WAITING).pop_front();
            self.now = next.map(|(notice, with)| {
                // (That takes a moment the first time, which is not to be missing at its beginning.)
                let began = Instant::now();
                let show = Show::new(&notice, picture[1]);
                with();
                Seen { show, t: 0.0, last: now + began.elapsed(), stands: false }
            });
        }
        let Some(seen) = &mut self.now else { return false };
        let passed = now.saturating_duration_since(seen.last).as_secs_f32();
        seen.last = seen.last.max(now);
        if behind {
            return self.pane.take().is_some();
        }
        seen.t += passed;
        if seen.t >= trophy::LASTS {
            self.now = None;
            self.pane = None;
            return true;
        }
        let still = Show::still(seen.t).is_some();
        if still && seen.stands && self.pane.is_some() {
            return false;
        }
        seen.stands = still;
        let (size, pixels) = seen.show.paint(seen.t);
        let texels = pixels.iter().map(|&[r, g, b, a]| u32::from_le_bytes([b, g, r, a])).collect();
        self.pane = Look::chosen().at(picture, size, &[]).map(|at| Arc::new(Pane { at, size, texels }));
        true
    }

    /// It where the player wants it, next to what is there already.
    pub(super) fn pane(&self, others: &[Arc<Pane>], picture: [u32; 2]) -> Option<Arc<Pane>> {
        let pane = self.pane.as_ref()?;
        let others: Vec<_> = others.iter().map(|o| [o.at[0], o.at[1], o.size[0], o.size[1]]).collect();
        let at = Look::chosen().at(picture, pane.size, &others)?;
        Some(if at == pane.at { pane.clone() } else { Arc::new(Pane { at, size: pane.size, texels: pane.texels.clone() }) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_after_the_other_and_none_behind_the_menu() {
        static HEARD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let heard = || HEARD.load(std::sync::atomic::Ordering::Relaxed);
        let of = |name: &str| -> (Notice, With) {
            let notice = Notice { heading: "Trophy unlocked".into(), name: name.into(), worth: "5".into(), unit: "G".into(), ..Notice::default() };
            (notice, Box::new(|| _ = HEARD.fetch_add(1, std::sync::atomic::Ordering::Relaxed)))
        };
        lock(&WAITING).extend([of("first"), of("second")]);
        let (mut trophies, picture) = (Trophies::default(), [1920, 1080]);
        let begins = Instant::now();
        assert!(!trophies.turn([0, 0], false, begins) && !trophies.turn(picture, true, begins) && trophies.soon().is_none());
        assert!(trophies.turn(picture, false, begins) && trophies.soon() == Some(MOVES) && heard() == 1);
        let t = begins + Duration::from_secs(1);
        assert!(trophies.turn(picture, false, t + Duration::from_secs(1)));
        let pane = trophies.pane(&[], picture).unwrap();
        assert!(pane.at[1] == 0 && pane.at[0] == (1920 - pane.size[0]) / 2);
        assert_eq!(pane.texels.len(), (pane.size[0] * pane.size[1]) as usize);
        // Nothing moves for a while, so it is not painted; and it makes room for a panel at the same place.
        assert!(!trophies.turn(picture, false, t + Duration::from_millis(1100)) && trophies.soon() > Some(MOVES));
        let bar = Arc::new(Pane { at: [800, 16], size: [320, 60], texels: Vec::new() });
        assert_eq!(trophies.pane(&[bar], picture).unwrap().at[1], 76);
        // The menu hides it, and no time passes for it meanwhile.
        assert!(trophies.turn(picture, true, t + Duration::from_millis(1200)) && trophies.pane(&[], picture).is_none());
        assert!(!trophies.turn(picture, true, t + Duration::from_secs(60)));
        assert!(trophies.turn(picture, false, t + Duration::from_secs(60)) && trophies.pane(&[], picture).is_some());
        // It ends, and the next one comes.
        assert!(trophies.turn(picture, false, t + Duration::from_secs(70)) && trophies.now.is_none());
        assert!(trophies.turn(picture, false, t + Duration::from_secs(70)) && trophies.now.is_some());
        assert!(lock(&WAITING).is_empty() && heard() == 2);
    }
}
