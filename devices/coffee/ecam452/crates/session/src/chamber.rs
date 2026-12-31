//! Temperature of the brew unit, from the water that has passed it.

use ecam_model::{demand::Valves, report::Report, time::Millis, units::Millilitres, view::Chamber};

/// Distance in encoder edges to the empty stroke from which the water passes
/// the brew unit.
const CLOSING: u16 = 90;
/// Most points, and the fewest.
const LIMITS: (i16, i16) = (-50, 250);
/// Points that a millilitre of cold water takes.
const COLD: i16 = 3;
/// Points from which the brew unit is hot.
const HOT: i16 = 120;
/// Interval in ms in which an open brew unit cools, and the points that it
/// loses then.
const COOLING: (u32, i16) = (20_000, 5);

/// Heat in the brew unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Heat {
    /// Volume of the pump job that is counted.
    counted: Millilitres,
    /// Points.
    points:  i16,
    /// Start of the interval.
    since:   Millis,
}

impl Heat {
    /// Follow the water that `valves` let through, `None` for water that does
    /// not count. `stroke` is the empty stroke.
    pub fn follow(&mut self, now: Millis, valves: Option<Valves>, report: &Report, stroke: Option<u16>) {
        let limit = stroke.unwrap_or(0).saturating_sub(CLOSING);
        let is_closed = report.position.unwrap_or(0) >= limit;
        if is_closed {
            if report.dispensed == Millilitres::ZERO {
                self.counted = Millilitres::ZERO;
            }
            let fresh = report.dispensed.saturating_sub(self.counted);
            if fresh > Millilitres::ZERO {
                self.counted = report.dispensed;
                let change: i16 = fresh.get().saturating_cast();
                let (least, most) = LIMITS;
                self.points = match valves {
                    Some(open) if open.boiler => self.points.saturating_add(change).min(most),
                    Some(_) => self.points.saturating_sub(change.saturating_mul(COLD)).max(least),
                    None => self.points,
                };
            }
        }
        let (interval, loss) = COOLING;
        if now.since(self.since) >= interval {
            self.since = now;
            if !is_closed && self.points > 0 {
                self.points = self.points.saturating_sub(loss).max(0);
            }
        }
    }

    /// Forget cold water.
    pub fn forget_cold(&mut self) { self.points = self.points.max(0); }

    /// Get the temperature.
    pub const fn get(self) -> Chamber {
        match self.points {
            ..0 => Chamber::Cold,
            HOT.. => Chamber::Hot,
            _ => Chamber::Warm,
        }
    }

    /// Whether hot water has left some heat.
    pub const fn is_warmed(self) -> bool { self.points > 0 }
}

#[cfg(test)]
mod tests {
    use super::Heat;
    use crate::phase::{BREW_PATH, CLOSED};
    use ecam_model::{demand::Valves, report::Report, time::Millis, units::Millilitres, view::Chamber};

    /// Let `volume` through a brew unit at `position`.
    fn pour(heat: &mut Heat, volume: u16, valves: Valves, position: u16) {
        for poured in 0..=volume {
            let report = Report { dispensed: Millilitres::new(poured), position: Some(position), ..Report::default() };
            heat.follow(Millis::START, Some(valves), &report, Some(460));
        }
    }

    #[test]
    fn hot_water_warms_and_cold_water_cools() {
        let mut heat = Heat::default();
        assert_eq!(heat.get(), Chamber::Warm, "unknown");
        pour(&mut heat, 119, BREW_PATH, 460);
        assert_eq!(heat.get(), Chamber::Warm, "119 points");
        pour(&mut heat, 200, BREW_PATH, 369);
        assert_eq!(heat.get(), Chamber::Warm, "an open brew unit lets nothing through");
        pour(&mut heat, 200, BREW_PATH, 370);
        assert_eq!((heat.get(), heat.points), (Chamber::Hot, 250), "hot");
        pour(&mut heat, 83, CLOSED, 460);
        assert_eq!((heat.get(), heat.points), (Chamber::Warm, 1), "three points for each cold millilitre");
        pour(&mut heat, 40, CLOSED, 460);
        assert_eq!((heat.get(), heat.points), (Chamber::Cold, -50), "cold");
        heat.forget_cold();
        assert_eq!(heat.get(), Chamber::Warm, "forgotten");
    }

    #[test]
    fn an_open_brew_unit_cools_by_five_points_in_20_s() {
        let mut heat = Heat::default();
        pour(&mut heat, 122, BREW_PATH, 460);
        let open = Report { position: Some(0), ..Report::default() };
        heat.follow(Millis::new(19_999), Some(BREW_PATH), &open, Some(460));
        assert_eq!(heat.points, 122, "not yet");
        heat.follow(Millis::new(20_000), Some(BREW_PATH), &open, Some(460));
        assert_eq!((heat.points, heat.get()), (117, Chamber::Warm), "cooler");
    }
}
