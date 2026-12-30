//! What the player chose for the sound, for `vcrr-sound`; and the output among it, which is no choice of a fixed list.
//!
//! The settings know an output by its place in a list this program makes for as long as it runs: those Windows has, in the order they were first seen,
//! and the chosen one if it is not among them. A place never becomes another output's. The file names the output as Windows does, in `audio_device`, and
//! as people do in `audio_device_name`, for the time when it is unplugged.
use std::sync::{Mutex, MutexGuard, PoisonError};

use vcrr_game::settings::{Choice, Ours, Setting, Target};
use vcrr_sound::{Latency, Output, Speakers};

pub(super) const DEVICE: &str = "audio_device";
pub(super) const NAME: &str = "audio_device_name";

struct Place {
    output: Output,
    /// It was there at the last look.
    there: bool,
}

struct Places {
    all: Vec<Place>,
    /// The setting with a choice for each of them, as the menus show it, and the names that were put into it.
    shown: Option<&'static Setting>,
}

static PLACES: Mutex<Places> = Mutex::new(Places { all: Vec::new(), shown: None });

fn places() -> MutexGuard<'static, Places> {
    PLACES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether this option is the output.
pub(super) fn is(of: &Setting) -> bool {
    of.target == Target::Ours(Ours::AudioDevice)
}

/// A name as it can stand in a line of the file, and on one of a menu.
fn plain(name: &str) -> String {
    let text: String = name.chars().map(|c| if c.is_control() || matches!(c, ';' | '#') { ' ' } else { c }).collect();
    text.trim().chars().take(80).collect()
}

impl Places {
    /// The place of an output with this id, which looks like one of Windows'; a new one if there is room.
    fn of(&mut self, id: &str, most: usize) -> Option<usize> {
        if let Some(at) = self.all.iter().position(|place| place.output.id.eq_ignore_ascii_case(id)) {
            return Some(at);
        }
        let looks_right = id.starts_with('{') && id.len() < 200 && id.chars().all(|c| c.is_ascii_graphic() && !matches!(c, ';' | '#' | '='));
        (looks_right && self.all.len() < most).then(|| {
            self.all.push(Place { output: Output { id: id.to_owned(), name: String::new() }, there: false });
            self.all.len() - 1
        })
    }

    /// Those that Windows has now. (An empty list says nothing: it is not there yet, or Windows did not answer.)
    fn are(&mut self, now: &[Output], most: usize) {
        if now.is_empty() {
            return;
        }
        for place in &mut self.all {
            place.there = false;
        }
        for output in now {
            if let Some(at) = self.of(&output.id, most) {
                self.all[at].there = true;
                if !output.name.is_empty() {
                    self.all[at].output.name = plain(&output.name);
                }
            }
        }
    }

    fn name(&self, at: usize) -> Option<(String, bool)> {
        let Place { output, there } = self.all.get(at)?;
        Some((if output.name.is_empty() { output.id.clone() } else { output.name.clone() }, *there))
    }
}

fn most(of: &Setting) -> usize {
    of.choices.len()
}

/// What the file, or a variable, says the output is: its place.
pub(super) fn place(of: &Setting, id: &str) -> Option<usize> {
    places().of(id.trim(), most(of))
}

/// What the file says its name is. (Windows' own goes before it.)
pub(super) fn named(of: &Setting, id: &str, name: &str) {
    let mut places = places();
    if let Some(at) = places.of(id.trim(), most(of)).filter(|&at| places.all[at].output.name.is_empty()) {
        places.all[at].output.name = plain(name);
    }
}

pub(super) fn output(at: usize) -> Option<Output> {
    places().all.get(at).map(|place| place.output.clone())
}

/// The option as the menus show it: with the outputs' names in the place of their numbers.
pub(super) fn shown(of: &'static Setting) -> &'static Setting {
    let now = vcrr_sound::outputs();
    let mut places = places();
    places.are(&now, most(of));
    let names: Vec<_> = (0..places.all.len()).filter_map(|at| places.name(at)).map(|(name, there)| if there { name } else { format!("{name} (unplugged)") }).collect();
    if let Some(shown) = places.shown.filter(|shown| shown.choices.iter().map(|c| c.text).eq(names.iter().map(String::as_str))) {
        return shown;
    }
    // (It stays for good, as everything that is `static`: a few hundred bytes, and only when an output comes or goes.)
    let choices: Vec<_> = names.into_iter().enumerate().map(|(at, name)| Choice { text: name.leak(), value: at as f64 + 1.0 }).collect();
    let new: &'static Setting = Box::leak(Box::new(Setting { choices: choices.leak(), ..*of }));
    places.shown = Some(new);
    new
}

/// The name of the output at a place, for a menu with words of its own, and whether it is there.
pub(crate) fn label(at: usize) -> Option<(String, bool)> {
    places().name(at)
}

/// Tells `vcrr-sound` what was chosen. (Those that count from the next start on are only told at one.)
pub(super) fn tell(what: Ours, value: Option<f64>) {
    let number = value.unwrap_or(0.0) as usize;
    match what {
        Ours::AudioDevice => vcrr_sound::set_output(number.checked_sub(1).and_then(output)),
        Ours::AudioVolume => vcrr_sound::set_volume(value.map_or(100, |v| v.clamp(0.0, 100.0).round() as u8)),
        Ours::AudioMuteBackground => vcrr_sound::set_mute_in_background(number == 1),
        Ours::AudioSpeakers => vcrr_sound::set_speakers(match number {
            2 => Speakers::Stereo,
            6 => Speakers::Surround51,
            8 => Speakers::Surround71,
            _ => Speakers::Auto,
        }),
        Ours::AudioLatency => vcrr_sound::set_latency(match number {
            1 => Latency::Low,
            2 => Latency::Safe,
            _ => Latency::Auto,
        }),
        Ours::AudioRealtime => vcrr_sound::set_realtime(number == 1),
        _ => {}
    }
}

/// Where the threads that decode run, in the words of `VCRR_AUDIO_CORES`.
pub(crate) fn cores() -> &'static str {
    match super::wanted(Target::Ours(Ours::AudioCores)) {
        Some(1.0) => "primary",
        Some(2.0) => "all",
        _ => "fast",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output_of(id: &str, name: &str) -> Output {
        Output { id: id.into(), name: name.into() }
    }

    #[test]
    fn a_place_stays_with_its_output_whatever_comes_and_goes() {
        let mut places = Places { all: Vec::new(), shown: None };
        // The chosen one, of which only the file knows yet.
        assert_eq!(places.of("{0.0.0}.{b}", 3), Some(0));
        places.are(&[output_of("{0.0.0}.{a}", "A; #1"), output_of("{0.0.0}.{B}", "B")], 3);
        assert_eq!((places.name(0), places.name(1)), (Some(("B".into(), true)), Some(("A   1".into(), true))));
        places.are(&[output_of("{0.0.0}.{c}", "C")], 3);
        assert_eq!((places.name(0), places.name(2)), (Some(("B".into(), false)), Some(("C".into(), true))));
        places.are(&[], 3);
        assert_eq!(places.name(2), Some(("C".into(), true)), "no answer is no news");
        assert_eq!(places.of("{0.0.0}.{d}", 3), None, "no room");
        assert_eq!(places.of("{0.0.0}.{C}", 3), Some(2));
    }

    #[test]
    fn what_is_no_name_of_windows_for_an_output_has_no_place() {
        let mut places = Places { all: Vec::new(), shown: None };
        for text in ["", "#1", "Speakers", "{a b}", "{a}=1"] {
            assert_eq!(places.of(text, 9), None, "{text}");
        }
        assert_eq!(places.of(&format!("{{{}}}", "a".repeat(300)), 9), None);
    }
}
