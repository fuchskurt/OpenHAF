//! What a firmware of the display board owes to its loader: it answers the
//! messages of an update, confirms its place and restarts.

use crate::{
    exchange::{ABSENT, Message, Program},
    time::{Moment, Span},
    update::{ANSWER, Answer, Outcome, REQUEST, Request, Standing},
};

/// Time with valid blocks after which a firmware works.
const PROOF: Span = Span::millis(10_000);

/// Time in which the answer to a restart is sent and can be asked again.
const FAREWELL: Span = Span::millis(50);

/// What the firmware has to do now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Duty {
    /// Confirm itself.
    Confirm,
    /// Reset the chip.
    Restart,
}

/// Valid blocks without a gap.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Talk {
    /// First one.
    first: Moment,
    /// Last one.
    last:  Moment,
}

/// Firmware that runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Resident {
    /// Whether it is confirmed.
    is_confirmed: bool,
    /// Time of a restart.
    restart:      Option<Moment>,
    /// State of the place.
    standing:     Standing,
    /// Link with the power board.
    talk:         Option<Talk>,
    /// Its version.
    version:      [u8; 3],
}

impl Resident {
    /// Note that it is confirmed, and the state of the place.
    #[inline]
    pub const fn confirm(&mut self, standing: Standing) {
        self.is_confirmed = true;
        self.standing = standing;
    }

    /// Get what is to be done now. It has to be called all the time.
    #[inline]
    #[must_use = "it has to be done"]
    pub fn duty(&mut self, now: Moment) -> Option<Duty> {
        self.talk = self.talk.filter(|talk| !talk.last.after(ABSENT).is_reached(now));
        if self.restart.is_some_and(|at| at.is_reached(now)) {
            return Some(Duty::Restart);
        }
        let has_worked = self.talk.is_some_and(|talk| talk.first.after(PROOF).is_reached(talk.last));
        (has_worked && !self.is_confirmed).then_some(Duty::Confirm)
    }

    /// Whether the power board has answered lately.
    #[inline]
    #[must_use = "the link is only checked"]
    pub const fn is_linked(&self) -> bool { self.talk.is_some() }

    /// Create the state after the start.
    #[inline]
    #[must_use = "the state is only made"]
    pub const fn new(version: [u8; 3], standing: Standing) -> Self {
        Self { is_confirmed: false, restart: None, standing, talk: None, version }
    }

    /// Take the message of a valid block, and get the answer to a request.
    #[inline]
    pub fn receive(&mut self, now: Moment, message: &Message) -> Option<Message> {
        let first = self.talk.map_or(now, |talk| talk.first);
        self.talk = Some(Talk { first, last: now });
        if message.kind() != REQUEST {
            return None;
        }
        let (command, request) = Request::read(message.content())?;
        let outcome = match request {
            Some(Request::Hold | Request::Start) => Outcome::Done,
            Some(Request::Restart) => {
                self.restart = Some(now.after(FAREWELL));
                Outcome::Done
            },
            Some(Request::Begin(_) | Request::Finish(_) | Request::Write(_)) | None => Outcome::Refused,
        };
        let answer = Answer {
            command,
            outcome,
            program: Program::Firmware,
            progress: 0,
            standing: self.standing,
            version: self.version,
        };
        Message::new(ANSWER, message.tag(), &answer.to_bytes())
    }

    /// Get the state of the place.
    #[inline]
    #[must_use = "the state is only read"]
    pub const fn standing(&self) -> Standing { self.standing }
}

#[cfg(test)]
mod tests {
    use super::{Duty, Resident};
    use crate::{
        exchange::{CONTENT, Message, Program},
        time::{Moment, Span},
        update::{ANSWER, Answer, Outcome, Part, REQUEST, Request, Standing},
    };

    /// Ask the firmware at this time.
    fn ask(resident: &mut Resident, millis: u32, request: Request<'_>) -> Option<(u8, Answer)> {
        let mut buffer = [0; CONTENT];
        let message = Message::new(REQUEST, 77, request.write(&mut buffer))?;
        let answer = resident.receive(Moment::new(0).after(Span::millis(millis)), &message)?;
        assert_eq!(answer.kind(), ANSWER, "kind of an answer");
        Some((answer.tag(), Answer::read(answer.content())?))
    }

    #[test]
    fn it_answers_as_the_firmware() {
        let mut resident = Resident::new([1, 2, 3], Standing::Fresh);
        for (request, command, outcome) in [
            (Request::Hold, 1, Outcome::Done),
            (Request::Start, 6, Outcome::Done),
            (Request::Write(Part { data: &[0; 4], offset: 0 }), 4, Outcome::Refused),
        ] {
            let answer = Answer {
                command,
                outcome,
                program: Program::Firmware,
                progress: 0,
                standing: Standing::Fresh,
                version: [1, 2, 3],
            };
            assert_eq!(ask(&mut resident, 1, request), Some((77, answer)), "{request:?}");
        }
        let now = Moment::new(0);
        assert_eq!(resident.receive(now, &Message::NONE), None, "nothing was asked");
        let other = Message::new(REQUEST, 1, &[0x10, 1]).and_then(|message| resident.receive(now, &message));
        assert_eq!(other, None, "another use of the kind");
        assert_eq!(resident.duty(now), None, "nothing to do");
    }

    #[test]
    fn it_restarts_after_its_answer() {
        let mut resident = Resident::new([1, 2, 3], Standing::Fresh);
        assert!(ask(&mut resident, 100, Request::Restart).is_some(), "an answer");
        let start = Moment::new(0);
        assert_eq!(resident.duty(start.after(Span::millis(149))), None, "the answer is on its way");
        assert_eq!(resident.duty(start.after(Span::millis(150))), Some(Duty::Restart), "then it restarts");
    }

    #[test]
    fn it_is_confirmed_after_ten_seconds_without_a_gap() {
        let mut resident = Resident::new([1, 2, 3], Standing::Fresh);
        let at = |millis| Moment::new(0).after(Span::millis(millis));
        assert!(!resident.is_linked(), "no block yet");
        let blocks = (0..9_900).step_by(100).chain((10_500..20_500).step_by(400));
        for millis in blocks {
            assert_eq!(resident.duty(at(millis)), None, "before the block at {millis} ms");
            assert_eq!(resident.receive(at(millis), &Message::NONE), None, "no request");
            assert_eq!(resident.duty(at(millis)), None, "at {millis} ms");
        }
        assert!(resident.is_linked(), "the power board answers");
        assert_eq!(resident.receive(at(20_500), &Message::NONE), None, "no request");
        assert_eq!(resident.duty(at(20_500)), Some(Duty::Confirm), "it works");
        resident.confirm(Standing::Confirmed);
        assert_eq!((resident.duty(at(20_500)), resident.standing()), (None, Standing::Confirmed), "once");
        assert_eq!(resident.duty(at(21_000)), None, "nothing to do");
        assert!(!resident.is_linked(), "the power board is away");
    }
}
