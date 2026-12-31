//! Obstacles that take the speed of a leg while its motor pushes as before.
//!
//! The force on a motor is what its duty should give without what its speed
//! shows. Within a few intervals of the regulator only an additional load can
//! slow a leg down whose voltage has not fallen, so the fall of its speed shows
//! this load, whatever the desk carries and however fast it goes. No gain or
//! time constant of the motor is needed, only what is normal for this desk.

use crate::sensors::Reading;
use deskshift_model::{
    legs::Legs,
    units::{Duty, Speed},
};

/// Intervals in which the voltage has to be steady, longer than the speed needs
/// to follow it.
const STEADY: usize = 7;

/// Intervals in which the speed falls.
const FALL: usize = 5;

/// Free ways after which the desk knows what is normal.
const KNOWN: u8 = 3;

/// Part of what is normal that a quieter way takes away.
const FADE: i32 = 8;

/// What free ways in a direction look like. A restart forgets it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Normal {
    /// Number of free ways.
    pub count: u8,
    /// Highest fall of the speed.
    pub fall:  i32,
}

impl Normal {
    /// Get the highest fall of a free way, `None` until there are enough ways.
    const fn known(self) -> Option<i32> { if self.count >= KNOWN { Some(self.fall) } else { None } }
}

/// Last intervals of a leg, the newest first.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Trace {
    /// Speeds and the wanted ones.
    speeds:   [(i32, i32); FALL],
    /// Voltages of the motor, 0 before the start.
    voltages: [i32; STEADY],
}

impl Trace {
    /// Take an interval, and get by how much the speed has fallen that neither
    /// the voltage nor the wanted speed explains.
    #[inline(never)]
    #[optimize(size)]
    fn take(&mut self, voltage: i32, speed: Speed, wanted: Speed) -> i32 {
        self.voltages.rotate_right(1);
        self.speeds.rotate_right(1);
        let [ref mut force, ..] = self.voltages;
        *force = voltage;
        let [ref mut newest, ..] = self.speeds;
        *newest = (speed.get(), wanted.get());
        let least = self.voltages.iter().copied().fold(voltage, i32::min);
        let most = self.voltages.iter().copied().fold(voltage, i32::max);
        // The motor has pushed all the time, and pushes no less than before. A
        // load that drives the motor makes its duty swing, which shows nothing.
        let is_pushing =
            least > 0_i32 && least.saturating_mul(2) >= voltage && voltage.saturating_mul(8) >= most.saturating_mul(7);
        if !is_pushing {
            return 0_i32;
        }
        let (fastest, highest) =
            self.speeds.iter().fold((0_i32, 0_i32), |(one, two), &(own, aim)| (one.max(own), two.max(aim)));
        let aimed = highest.saturating_sub(wanted.get());
        fastest.saturating_sub(speed.get()).saturating_sub(aimed)
    }
}

/// Comparison of the start of a way with what is normal.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Observer {
    /// Highest fall.
    fall:   i32,
    /// Whether it has shown an obstacle.
    is_hit: bool,
    /// Legs.
    legs:   Legs<Trace>,
    /// What is normal.
    normal: Normal,
}

impl Observer {
    /// Begin a way for which this is `normal`.
    #[inline]
    #[must_use = "the comparison is only made"]
    pub fn new(normal: Normal) -> Self { Self { normal, ..Self::default() } }

    /// Take the `duties` of the last interval, and the `speeds` that they have
    /// given and that were wanted. Get whether a leg has lost more than is
    /// normal and the speed `margin`.
    #[inline]
    #[must_use = "the desk has to stop then"]
    #[optimize(size)]
    pub fn take(
        &mut self,
        reading: &Reading,
        duties: Legs<Duty>,
        speeds: Legs<Speed>,
        wanted: Legs<Speed>,
        margin: Speed,
    ) -> bool {
        let voltages =
            duties.map(|duty| i32::from(duty.get()).saturating_mul(reading.supply.get().into()).wrapping_shr(12));
        let one = self.legs.one.take(voltages.one, speeds.one, wanted.one);
        let two = self.legs.two.take(voltages.two, speeds.two, wanted.two);
        let fall = one.max(two);
        self.fall = self.fall.max(fall);
        self.is_hit = self.normal.known().is_some_and(|usual| fall > usual.saturating_add(margin.get()));
        self.is_hit
    }

    /// Add this way to what is `normal` if it was free. One that has shown an
    /// obstacle clears it, because it may be wrong.
    #[inline]
    #[optimize(size)]
    pub fn teach(&self, normal: &mut Normal, is_free: bool) {
        *normal = match is_free {
            _ if self.is_hit => Normal::default(),
            true => {
                let quieter = normal.fall.saturating_sub(normal.fall.div_euclid(FADE));
                Normal { count: normal.count.saturating_add(1), fall: self.fall.max(quieter) }
            },
            false => return,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::{Normal, Observer};
    use crate::sensors::Reading;
    use deskshift_model::{
        legs::Legs,
        units::{Duty, Level, Speed},
    };

    /// Drive with these duties and speeds, and get whether a leg meets
    /// something.
    fn drive(normal: Normal, supply: u16, values: &[(u16, i32)]) -> (bool, Observer) {
        let mut observer = Observer::new(normal);
        let mut is_hit = false;
        let mut last = Reading { supply: Level::new(3_200), ..Reading::default() };
        for (index, &(duty, speed)) in values.iter().enumerate() {
            if index == values.len().strict_sub(2) {
                last.supply = Level::new(supply);
            }
            let duties = Legs::both(Duty::new(duty));
            is_hit |= observer.take(
                &last,
                duties,
                Legs { one: Speed::new(speed), two: Speed::new(300) },
                Legs::both(Speed::new(300)),
                Speed::new(100),
            );
        }
        (is_hit, observer)
    }

    /// Get what is normal after `count` free ways.
    fn normal(count: u8) -> Normal {
        let mut normal = Normal::default();
        for _ in 0..count {
            drive(normal, 3_200, &[(1_000, 300_i32); 12]).1.teach(&mut normal, true);
        }
        normal
    }

    /// Drive evenly for ten intervals, and end with these.
    fn end_with(before: (u16, i32), last: (u16, i32)) -> [(u16, i32); 12] {
        let mut values = [(1_000_u16, 300_i32); 12];
        for (value, end) in values.iter_mut().skip(10).zip([before, last]) {
            *value = end;
        }
        values
    }

    #[test]
    fn only_a_fall_without_a_reason_shows_an_obstacle() {
        let fall = end_with((1_010, 230_i32), (1_100, 150_i32));
        assert!(drive(normal(3), 3_200, &fall).0, "the motor pushes on");
        assert!(!drive(normal(2), 3_200, &fall).0, "it does not know enough");
        assert!(!drive(normal(3), 2_500, &fall).0, "a weak supply");
        let released = end_with((700, 230_i32), (720, 150_i32));
        assert!(!drive(normal(3), 3_200, &released).0, "less duty");
    }

    #[test]
    fn a_wrong_obstacle_does_not_come_again() {
        let fall = end_with((1_000, 300_i32), (1_100, 150_i32));
        let mut known = normal(3);
        let (is_hit, observer) = drive(known, 3_200, &fall);
        observer.teach(&mut known, false);
        assert_eq!((is_hit, known), (true, Normal::default()), "it learns again");
        for _ in 0_u8..3 {
            let (is_again, next) = drive(known, 3_200, &fall);
            assert!(!is_again, "it only learns");
            next.teach(&mut known, true);
        }
        assert!(!drive(known, 3_200, &fall).0, "it is normal");
    }
}
