//! What a firmware of the display board owes to its loader: it answers the
//! messages of an update, and restarts.

use crate::{
    exchange::{ABSENT, Message, Program},
    update::{ANSWER, Answer, Outcome, REQUEST, Request},
};
use ecam_model::time::Millis;

/// Time in ms in which the answer to a restart is sent and can be asked again.
const FAREWELL: u32 = 50;

/// Firmware that runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Resident {
    /// Last valid block.
    heard:   Option<Millis>,
    /// Time of a restart.
    restart: Option<Millis>,
    /// Its version.
    version: [u8; 3],
}

impl Resident {
    /// Whether the power board has answered lately.
    #[inline]
    #[must_use = "the link is only checked"]
    pub fn is_linked(&self, now: Millis) -> bool { self.heard.is_some_and(|heard| now < heard.after(ABSENT)) }

    /// Whether the chip has to be reset now.
    #[inline]
    #[must_use = "the chip has to be reset"]
    pub fn is_restarting(&self, now: Millis) -> bool { self.restart.is_some_and(|at| now >= at) }

    /// Create the state after the start.
    #[inline]
    #[must_use = "the state is only made"]
    pub const fn new(version: [u8; 3]) -> Self { Self { heard: None, restart: None, version } }

    /// Take the message of a valid block, and get the answer to a request.
    #[inline]
    pub fn receive(&mut self, now: Millis, message: &Message) -> Option<Message> {
        self.heard = Some(now);
        if message.kind() != REQUEST {
            return None;
        }
        let (command, request) = Request::read(message.content())?;
        let outcome = match request {
            Some(Request::Hold | Request::Start) => Outcome::Done,
            Some(Request::Restart) => {
                self.restart = self.restart.or_else(|| Some(now.after(FAREWELL)));
                Outcome::Done
            },
            Some(Request::Begin(_) | Request::Finish(_) | Request::Write(_)) | None => Outcome::Refused,
        };
        let answer = Answer { command, outcome, program: Program::Firmware, progress: 0, version: Some(self.version) };
        Message::new(ANSWER, message.tag(), &answer.to_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::Resident;
    use crate::{
        exchange::{CONTENT, Message, Program},
        update::{ANSWER, Answer, Outcome, Part, REQUEST, Request},
    };
    use ecam_model::time::Millis;

    /// Ask the firmware at this time.
    fn ask(resident: &mut Resident, millis: u64, request: Request<'_>) -> Option<(u8, Answer)> {
        let mut buffer = [0; CONTENT];
        let message = Message::new(REQUEST, 77, request.write(&mut buffer))?;
        let answer = resident.receive(Millis::new(millis), &message)?;
        assert_eq!(answer.kind(), ANSWER, "kind of an answer");
        Some((answer.tag(), Answer::read(answer.content())?))
    }

    #[test]
    fn it_answers_as_the_firmware() {
        let mut resident = Resident::new([1, 2, 3]);
        for (request, command, outcome) in [
            (Request::Hold, 1, Outcome::Done),
            (Request::Start, 6, Outcome::Done),
            (Request::Write(Part { data: &[0; 16], offset: 0 }), 4, Outcome::Refused),
        ] {
            let answer = Answer { command, outcome, program: Program::Firmware, progress: 0, version: Some([1, 2, 3]) };
            assert_eq!(ask(&mut resident, 1, request), Some((77, answer)), "{request:?}");
        }
        let now = Millis::START;
        assert_eq!(resident.receive(now, &Message::NONE), None, "nothing was asked");
        let other = Message::new(REQUEST, 1, &[0x10, 1]).and_then(|message| resident.receive(now, &message));
        assert_eq!(other, None, "another use of the kind");
        assert!(!resident.is_restarting(Millis::new(1_000)), "nothing to do");
    }

    #[test]
    fn it_restarts_after_its_answer() {
        let mut resident = Resident::new([1, 2, 3]);
        assert!(ask(&mut resident, 100, Request::Restart).is_some(), "an answer");
        assert!(ask(&mut resident, 140, Request::Restart).is_some(), "and another one");
        assert!(!resident.is_restarting(Millis::new(149)), "the answer is on its way");
        assert!(resident.is_restarting(Millis::new(150)), "then it restarts");
    }

    #[test]
    fn it_knows_whether_the_power_board_answers() {
        let mut resident = Resident::new([1, 2, 3]);
        assert!(!resident.is_linked(Millis::START), "no block yet");
        assert_eq!(resident.receive(Millis::new(100), &Message::NONE), None, "no request");
        assert!(resident.is_linked(Millis::new(599)), "a valid block");
        assert!(!resident.is_linked(Millis::new(600)), "none for 500 ms");
    }
}
