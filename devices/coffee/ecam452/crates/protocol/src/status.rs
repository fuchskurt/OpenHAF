//! Status frame for the control board.

use crate::{
    check::Check,
    exchange::HEADER,
    frame::{Draft, Frame},
    machine::{code, inputs},
};
use ecam_model::{
    checksum::Checksum,
    observation::Inputs,
    view::{Alarm, View},
};

/// Reported function code while the machine needs service.
const SERVICE: u8 = 0x73;
/// Function code of the ready machine.
const READY: u8 = 0x67;

/// Beans in the hopper, as the radio module counts them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Beans {
    /// Enough, or not counted.
    #[default]
    Enough,
    /// Few are left.
    Low,
}

/// What the link adds to the state of the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Receipt {
    /// Action of the last command, 0 without a new command.
    pub action:     u8,
    /// Alarms of the link itself, bits of the fourth byte.
    pub alarms:     u8,
    /// Whether the radio module counted that few beans are left.
    pub beans:      Beans,
    /// Errors of the last recipe.
    pub errors:     u8,
    /// Whether the user sets the amounts of the last beverage, or has set them.
    pub is_learned: bool,
}

/// Get the function code for the control board.
const fn function(view: &View) -> u8 { if is_served(view) { SERVICE } else { view.function } }

/// Whether the machine says that it needs service instead of what it does.
const fn is_served(view: &View) -> bool { view.alarms.contains(Alarm::Service) }

/// Get the status frame, 18 bytes, or 27 bytes with the amounts of a beverage
/// that the user sets.
pub fn status(view: &View, seen: &Inputs, receipt: Receipt, checksum: &mut dyn Checksum) -> Frame {
    let step = if is_served(view) && !matches!(view.step, 1 | 2) { 0 } else { view.step };
    let mut draft = Draft::new(HEADER);
    draft.extend(&[1, function(view), receipt.action, step]);
    let mut alarms = view.alarms;
    // The control board shows a message, which must not disturb a program.
    if receipt.beans == Beans::Low && view.function == READY {
        alarms.set(Alarm::BeansEmpty, true);
    }
    let [first, second, third, fourth] = alarms.bytes();
    draft.extend(&[first, second, third, fourth | receipt.alarms]);
    draft.extend(&inputs(seen));
    draft.extend(&[code(seen.accessory), view.progress.min(100), receipt.errors]);
    if receipt.is_learned {
        for (id, amount) in [(1, view.coffee.get()), (9, view.milk), (15, view.water.get())] {
            draft.extend(&[id]);
            draft.extend(&amount.to_be_bytes());
        }
    }
    draft.seal(Check::Crc, checksum)
}

#[cfg(test)]
mod tests {
    use super::{Receipt, status};
    use crate::test_support::idle;
    use ecam_model::{
        checksum::Software,
        observation::{Accessory, Inputs},
        units::Millilitres,
        view::{Alarm, Alarms, View},
    };

    #[test]
    fn the_status_is_that_of_the_original() {
        // All inputs low, recorded from the original.
        let low = Inputs {
            accessory: Accessory::HotMilkCleaning,
            codes: [false; 4],
            container: true,
            home: true,
            is_full_sure: true,
            is_low_sure: true,
            key: true,
            tank: true,
            ..Inputs::default()
        };
        let mut view = View { function: 0x69, step: 3, ..View::default() };
        let expected = [0xF0, 0x11, 1, 0x69, 0, 3, 0, 0, 0, 0, 0x97, 0, 0x20, 4, 0, 0];
        assert!(status(&view, &low, Receipt::default(), &mut Software).bytes().starts_with(&expected), "in standby");
        view.alarms.set(Alarm::Usual, true);
        assert_eq!(
            status(&view, &idle(), Receipt::default(), &mut Software).bytes().get(6..14),
            Some(&[0, 0, 1, 0, 0, 0x20, 0, 0][..])
        );
    }

    #[test]
    fn each_input_has_its_bit() {
        let base = Inputs { home: true, ..idle() };
        for (inputs, bytes, name) in [
            (base, [0, 0, 0], "nothing"),
            (Inputs { codes: [false, true, true, true], ..base }, [0x01, 0, 0], "PB14"),
            (Inputs { codes: [true, false, true, true], ..base }, [0x02, 0, 0], "PB10"),
            (Inputs { codes: [true, true, false, true], ..base }, [0x04, 0, 0], "PB11"),
            (Inputs { codes: [true, true, true, false], ..base }, [0x80, 0, 0], "PA8"),
            (Inputs { tank: false, ..base }, [0x08, 0, 0], "the tank"),
            (Inputs { is_full_sure: false, ..base }, [0, 0x01, 0], "PB12 is not steady"),
            (Inputs { is_low_sure: false, ..base }, [0, 0x10, 0], "PB13 is not steady"),
            (Inputs { pb12: false, ..base }, [0x10, 0, 0], "PB12"),
            (Inputs { is_water_low: true, ..base }, [0x20, 0, 0], "the water"),
            (Inputs { container: false, ..base }, [0x40, 0, 0], "the container"),
            (Inputs { home: false, ..base }, [0, 0x20, 0], "the home switch"),
            (Inputs { pressed: true, ..base }, [0, 0x40, 0], "the upper switch"),
            (Inputs { key: true, ..base }, [0, 0, 0x20], "the key"),
        ] {
            let frame = status(&View::default(), &inputs, Receipt::default(), &mut Software);
            assert_eq!(frame.bytes().get(10..13), Some(&bytes[..]), "{name}");
        }
    }

    #[test]
    fn amounts_follow_only_while_the_user_sets_them() {
        let view = View { coffee: Millilitres::new(300), milk: 0x102, water: Millilitres::new(5), ..View::default() };
        let frame = status(&view, &idle(), Receipt { is_learned: true, ..Receipt::default() }, &mut Software);
        assert_eq!(frame.bytes().len(), 27, "the long frame");
        assert_eq!(frame.bytes().get(16..25), Some(&[1, 1, 44, 9, 1, 2, 15, 0, 5][..]), "with all amounts");
        assert_eq!(status(&view, &idle(), Receipt::default(), &mut Software).bytes().len(), 18, "the short frame");
    }

    #[test]
    fn a_machine_that_needs_service_says_so() {
        let mut alarms = Alarms::default();
        alarms.set(Alarm::Service, true);
        for (function, step, expected) in [(0x67, 3, [0x73, 0, 0]), (0x67, 2, [0x73, 0, 2])] {
            let view = View { alarms, function, step, ..View::default() };
            let frame = status(&view, &idle(), Receipt::default(), &mut Software);
            assert_eq!(frame.bytes().get(3..6), Some(&expected[..]), "function {function:#X}, step {step}");
        }
    }

    #[test]
    fn a_receipt_is_part_of_the_status() {
        let view = View { progress: 200, ..View::default() };
        let frame =
            status(&view, &idle(), Receipt { action: 7, alarms: 0x20, errors: 5, ..Receipt::default() }, &mut Software);
        assert_eq!(frame.bytes().get(4), Some(&7), "the action");
        assert_eq!(frame.bytes().get(9), Some(&0x20), "the alarms of the link");
        assert_eq!(frame.bytes().get(14..16), Some(&[100, 5][..]), "limited progress and the errors");
    }
}
