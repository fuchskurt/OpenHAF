//! Tasks of the firmware, for the parts of the board.

#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::board::{
    checker::Checker,
    chip::Chip,
    lift::Desk,
    serial::{Receiver, Sender},
    surge::{self, Surge},
    watchdog::Feeder,
};
use controller::PROFILE;
use core::future::Future;
use deskshift_app::{
    storage::Store,
    tasks::{guard, keeper, lift, remote, supervisor},
};
use deskshift_control::desk::{Experience, Note};
use deskshift_model::settings::Settings;
use deskshift_protocol::reply::Identity;
use embassy_stm32::{flash::Flash, mode::Async};

/// Records in the flash of the chip.
pub type Records = Store<Flash<'static, Async>, Checker>;

/// Watch over the motor currents.
#[embassy_executor::task]
pub fn current(watch: Surge) -> impl Future<Output = !> { surge::run(watch) }

/// Independent guard of the motors.
#[embassy_executor::task]
pub fn guard(ports: guard::Ports) -> impl Future<Output = !> { guard::run(&PROFILE, ports) }

/// Records in the flash.
#[embassy_executor::task]
pub fn keeper(store: Records, ports: keeper::Ports) -> impl Future<Output = !> { keeper::run(store, ports) }

/// Lift control.
#[embassy_executor::task]
pub fn lift(desk: Desk, settings: Settings, stored: (Note, Experience), ports: lift::Ports) -> impl Future<Output = !> {
    lift::run::<Chip, _>(desk, &PROFILE, settings, stored, ports)
}

/// Remote control.
#[embassy_executor::task]
pub fn remote(
    port: (Receiver, Sender),
    checker: Checker,
    known: (Identity, Settings),
    ports: remote::Ports,
) -> impl Future<Output = !> {
    let (receiver, sender) = port;
    remote::run::<Chip, _, _, _>(receiver, sender, checker, known, ports)
}

/// Watchdog supervision.
#[embassy_executor::task]
pub fn supervisor(watchdog: Feeder, ports: supervisor::Ports) -> impl Future<Output = !> {
    supervisor::run::<Chip, _>(watchdog, ports)
}
