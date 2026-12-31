//! Life of the jobs of an actuator.

use ecam_model::{
    demand::{Job, Order},
    fault::Fault,
    report::Progress,
};

/// What an actuator has to do with its order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Call<T> {
    /// Continue the job.
    Continue,
    /// Start this job.
    Start(T),
    /// Be off.
    Stop,
}

/// Whether an actuator may work.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clearance {
    /// It may.
    Free,
    /// It may not, and its job is lost.
    Refused,
    /// A new job has to wait for another actuator.
    Waiting,
}

/// Last job of an actuator.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Slot {
    /// Last job that was started or refused, which never starts again.
    job:      Option<Job>,
    /// Progress.
    progress: Progress,
}

impl Slot {
    /// Get what to do with `order`.
    pub fn call<T>(&mut self, order: Option<Order<T>>, clearance: Clearance) -> Call<T> {
        let Some(Order { job, task }) = order else {
            self.stop();
            return Call::Stop;
        };
        let is_known = self.job == Some(job);
        match clearance {
            Clearance::Refused => {
                self.stop();
                if !is_known {
                    self.job = Some(job);
                    self.progress = Progress::Idle;
                }
                Call::Stop
            },
            Clearance::Free | Clearance::Waiting if is_known => {
                if self.progress == Progress::Running(job) {
                    Call::Continue
                } else {
                    Call::Stop
                }
            },
            Clearance::Waiting => {
                self.progress = Progress::Running(job);
                Call::Stop
            },
            Clearance::Free => {
                self.job = Some(job);
                self.progress = Progress::Running(job);
                Call::Start(task)
            },
        }
    }

    /// Give the running job up.
    pub const fn fail(&mut self, fault: Fault) {
        if let Progress::Running(job) = self.progress {
            self.progress = Progress::Failed(job, fault);
        }
    }

    /// Finish the running job.
    pub const fn finish(&mut self) {
        if let Progress::Running(job) = self.progress {
            self.progress = Progress::Done(job);
        }
    }

    /// Create a slot without a job.
    pub const fn new() -> Self { Self { job: None, progress: Progress::Idle } }

    /// Get the progress.
    pub const fn progress(&self) -> Progress { self.progress }

    /// Stop the running job.
    const fn stop(&mut self) {
        if matches!(self.progress, Progress::Running(_)) {
            self.progress = Progress::Idle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Call, Clearance, Slot};
    use ecam_model::{
        demand::{Job, Order},
        fault::Fault,
        report::Progress,
    };

    /// Get the job of the tests.
    fn job() -> Job { Job::default().next() }

    /// Get the order of the tests.
    fn order() -> Order<u8> { Order { job: job(), task: 5 } }

    #[test]
    fn a_job_runs_once() {
        let mut slot = Slot::default();
        assert_eq!(slot.call(Some(order()), Clearance::Free), Call::Start(5), "a new job");
        assert_eq!(slot.call(Some(order()), Clearance::Free), Call::Continue, "the same job");
        slot.finish();
        assert_eq!(slot.progress(), Progress::Done(job()), "finished");
        assert_eq!(slot.call(Some(order()), Clearance::Free), Call::Stop, "it does not start again");
        assert_eq!(slot.call::<u8>(None, Clearance::Free), Call::Stop, "nothing to do");
        assert_eq!(slot.progress(), Progress::Done(job()), "the result stays readable");
    }

    #[test]
    fn a_stopped_job_never_resumes() {
        let mut slot = Slot::default();
        assert_eq!(slot.call(Some(order()), Clearance::Free), Call::Start(5), "a new job");
        assert_eq!(slot.call(Some(order()), Clearance::Refused), Call::Stop, "refused while it runs");
        assert_eq!(slot.progress(), Progress::Idle, "stopped");
        assert_eq!(slot.call(Some(order()), Clearance::Free), Call::Stop, "not resumed");
        let next = Some(Order { job: job().next(), task: 6_u8 });
        assert_eq!(slot.call(next, Clearance::Refused), Call::Stop, "refused before it runs");
        assert_eq!(slot.call(next, Clearance::Free), Call::Stop, "lost, too");
    }

    #[test]
    fn a_waiting_job_starts_later() {
        let mut slot = Slot::default();
        assert_eq!(slot.call(Some(order()), Clearance::Waiting), Call::Stop, "another actuator works");
        assert_eq!(slot.progress(), Progress::Running(job()), "accepted");
        assert_eq!(slot.call(Some(order()), Clearance::Free), Call::Start(5), "now");
        assert_eq!(slot.call(Some(order()), Clearance::Waiting), Call::Continue, "a running job does not wait");
    }

    #[test]
    fn a_failed_job_keeps_its_fault() {
        let mut slot = Slot::default();
        slot.fail(Fault::NoFlow);
        assert_eq!(slot.progress(), Progress::Idle, "nothing ran");
        assert_eq!(slot.call(Some(order()), Clearance::Free), Call::Start(5), "a new job");
        slot.fail(Fault::NoFlow);
        slot.finish();
        assert_eq!(slot.call(Some(order()), Clearance::Refused), Call::Stop, "off");
        assert_eq!(slot.progress(), Progress::Failed(job(), Fault::NoFlow), "the fault stays readable");
    }
}
