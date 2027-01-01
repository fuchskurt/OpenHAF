//! What breaks.

/// Boiler sensor.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Sensor {
    /// Away from the boiler, it cools to the temperature of the room.
    Detached,
    /// Works.
    #[default]
    Good,
    /// Shows only this many percent of the warmth.
    Loose(u8),
    /// Interrupted.
    Open,
    /// Shorted.
    Shorted,
    /// Always the same reading.
    Stuck(u16),
}

/// Task of the firmware.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Task {
    /// Program and actuators.
    Control,
    /// Converter.
    Converter,
    /// Guard.
    Guard,
    /// Half waves.
    Power,
    /// Watchdog.
    Supervisor,
    /// Slow inputs.
    Switches,
}

/// Input or load that breaks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Defect {
    /// The hopper has no beans.
    BeansEmpty,
    /// The brew unit is blocked where it is.
    Blocked,
    /// The flow meter counts noise in each ms, with this many ms between edges.
    Chatter(u32),
    /// The grounds container is missing.
    ContainerMissing,
    /// The zero crossings are not seen, but the loads still have mains.
    CrossingsLost,
    /// The EEPROM refuses page writes.
    Eeprom,
    /// All tasks stand still.
    Hang,
    /// The home switch always gives this level.
    Home(bool),
    /// The mains is gone.
    MainsLost,
    /// The flow meter does not turn.
    MeterDead,
    /// The motor of the brew unit does not pull.
    MotorDead,
    /// Spikes at the input for the zero crossings.
    Noise,
    /// The upper switch always gives this level.
    Pressed(bool),
    /// The pump moves nothing.
    PumpDead,
    /// The boiler sensor.
    Sensor(Sensor),
    /// The board measures this voltage, whatever the mains has.
    Shown(u16),
    /// The control board is silent.
    Silent,
    /// A task stands still.
    Stopped(Task),
    /// The tank is missing.
    TankMissing,
    /// The triac of the boiler always conducts.
    TriacShorted,
    /// The mains has this voltage.
    Voltage(u16),
}
