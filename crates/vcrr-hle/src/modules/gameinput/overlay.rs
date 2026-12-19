//! Keyboard reads shared by the layer's own keys (F9's panel sizes).

use super::KeyState;

/// The virtual keys of Shift: either, the left, the right.
const SHIFTS: [u8; 3] = [0x10, 0xA0, 0xA1];

/// Whether a Shift key is held in this poll.
pub(super) fn shift_held(keys: &[KeyState]) -> bool {
    keys.iter().any(|k| SHIFTS.contains(&k.virtual_key))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(vk: u8) -> KeyState {
        KeyState { virtual_key: vk, ..Default::default() }
    }

    #[test]
    fn either_shift_key_counts_and_other_keys_do_not() {
        assert!(shift_held(&[key(0xA0)]));
        assert!(shift_held(&[key(0x41), key(0xA1)]));
        assert!(!shift_held(&[key(0x41)]));
        assert!(!shift_held(&[]));
    }
}
