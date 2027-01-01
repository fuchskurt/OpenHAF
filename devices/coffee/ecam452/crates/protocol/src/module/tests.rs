use super::Supervisor;
use ecam_model::time::Millis;
use ecam_settings::{id::Id, parameters::Parameters};

/// Get parameters with the module turned on.
fn wireless() -> Parameters {
    let mut parameters = Parameters::default();
    assert_eq!(parameters.set(Id::RADIO, 1), Ok(()), "the module is on");
    parameters
}

#[test]
fn the_settings_turn_the_module_on_and_off() {
    let mut supervisor = Supervisor::default();
    supervisor.step(Millis::new(89_999), &Parameters::default());
    assert!(supervisor.is_on(), "it may have a new firmware at the start");
    supervisor.receive(Millis::new(89_999));
    supervisor.step(Millis::new(90_000), &Parameters::default());
    assert_eq!(supervisor, Supervisor::Off, "off by default, whatever it sends");
    supervisor.receive(Millis::new(90_001));
    assert!(!supervisor.is_on(), "a packet does not turn it on");
    supervisor.step(Millis::new(100_000), &wireless());
    assert_eq!(supervisor, Supervisor::On(Millis::new(100_000)), "the settings turn it on");
    supervisor.step(Millis::new(200_000), &Parameters::default());
    assert!(supervisor.is_on() && !supervisor.is_failing(), "it has time for a new firmware");
    assert_eq!(supervisor.deadline(), Some(Millis::new(290_000)), "but not for long");
    supervisor.step(Millis::new(290_000), &Parameters::default());
    assert_eq!(supervisor, Supervisor::Off, "then it is off");
}

#[test]
fn a_module_that_is_wanted_again_stays_on() {
    let mut supervisor = Supervisor::default();
    supervisor.step(Millis::new(10), &wireless());
    supervisor.step(Millis::new(20), &Parameters::default());
    assert_eq!(supervisor, Supervisor::Leaving(Millis::new(20)), "turned off");
    supervisor.step(Millis::new(30), &wireless());
    assert_eq!(supervisor, Supervisor::On(Millis::new(30)), "and on again");
}

#[test]
fn a_silent_module_is_a_fault_until_its_next_packet() {
    let mut supervisor = Supervisor::default();
    supervisor.step(Millis::START, &wireless());
    supervisor.receive(Millis::new(5_000));
    assert_eq!(supervisor.deadline(), Some(Millis::new(125_000)), "the time after a packet");
    supervisor.step(Millis::new(124_999), &wireless());
    assert!(!supervisor.is_failing(), "it still has time");
    supervisor.step(Millis::new(125_000), &wireless());
    assert!(supervisor.is_failing() && supervisor.is_on(), "it stays on");
    assert_eq!(supervisor.deadline(), None, "nothing else follows");
    supervisor.receive(Millis::new(200_000));
    assert!(!supervisor.is_failing(), "it is back");
}
