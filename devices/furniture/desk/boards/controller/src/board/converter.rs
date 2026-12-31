//! Converter, whose DMA collects the readings of all inputs.

use crate::board::{Irqs, surge::Surge};
use controller::SURGE;
use deskshift_control::sensors::{Frame, SCANS, Scan};
use deskshift_model::{legs::Legs, units::Level};
use embassy_stm32::{
    Peri,
    adc::{
        Adc,
        AdcChannel as _,
        Clock,
        Config,
        Oversampling,
        OversamplingRatio,
        RingBufferedAdc,
        SampleTime,
        SyncDiv,
        WatchdogChannels,
        WatchdogIndex,
    },
    dma::RingBufferTableSlot,
    pac::{self, adc::Adc as Registers},
    peripherals::{ADC1, DMA1_CH1, PA3, PA6, PA7, PB1, PB2, PB10, PB11, PB12},
};

/// Number of inputs.
const INPUTS: usize = 8;

/// Readings of a frame.
const FRAME: usize = INPUTS.strict_mul(SCANS);

/// Readings of the memory, two frames.
const ROOM: usize = FRAME.strict_mul(2);

/// Index of the DMA channel.
const CHANNEL: usize = 0;

/// Time for an input: 5 µs at 16 MHz.
const SAMPLE: SampleTime = SampleTime::Cycles79_5;

/// Memory of the DMA.
pub struct Memory {
    /// Readings.
    readings: [u16; ROOM],
    /// Table of the DMA.
    slot:     RingBufferTableSlot,
}

impl Memory {
    /// Create an empty memory.
    pub const fn new() -> Self { Self { readings: [0; ROOM], slot: RingBufferTableSlot::new() } }
}

/// Inputs in the order of their channels.
pub struct Pins {
    /// Current of motor 1, channel 11.
    pub current_one: Peri<'static, PB10>,
    /// Current of motor 2, channel 10.
    pub current_two: Peri<'static, PB2>,
    /// Hall sensors of motor 1, channel 3.
    pub hall_one:    Peri<'static, PA3>,
    /// Hall sensors of motor 2, channel 9.
    pub hall_two:    Peri<'static, PB1>,
    /// Obstacle sensor A, channel 6.
    pub pressure_a:  Peri<'static, PA6>,
    /// Obstacle sensor B, channel 7.
    pub pressure_b:  Peri<'static, PA7>,
    /// Supply, channel 15.
    pub supply:      Peri<'static, PB11>,
    /// Temperature, channel 16.
    pub temperature: Peri<'static, PB12>,
}

/// Converter that runs all the time.
pub struct Converter(RingBufferedAdc<'static, Registers>);

impl Converter {
    /// Wait for the next frame, `None` if readings are lost.
    pub async fn frame(&mut self) -> Option<Frame> {
        let mut readings = [0; FRAME];
        if self.0.read(&mut readings).await.is_err() {
            // The next frame begins with the first place again, or less time
            // would be left for each one.
            self.stop();
            return None;
        }
        let mut frame = Frame::default();
        for (scan, values) in frame.iter_mut().zip(readings.as_chunks::<INPUTS>().0) {
            *scan = to_scan(values.map(Level::new));
        }
        Some(frame)
    }

    /// Set the converter up, and get the watch over the currents, too.
    pub fn new(
        adc: Peri<'static, ADC1>,
        channel: Peri<'static, DMA1_CH1>,
        pins: Pins,
        memory: &'static mut Memory,
    ) -> (Self, Surge) {
        let mut config = Config::default();
        config.clock = Clock::Sync(SyncDiv::Div4);
        // The converter takes the mean of two conversions itself.
        config.oversampling = Some(Oversampling::new(OversamplingRatio::X2, 1));
        let mut converter = Adc::new(adc, Irqs, config);
        let currents = WatchdogChannels::from_channel(&pins.current_two).add_channel(&pins.current_one);
        let watchdog = converter.enable_watchdog(WatchdogIndex::Awd2, currents, 0, SURGE.get().into());
        let sequence = [
            pins.hall_one.degrade_adc(),
            pins.pressure_a.degrade_adc(),
            pins.pressure_b.degrade_adc(),
            pins.hall_two.degrade_adc(),
            pins.current_two.degrade_adc(),
            pins.current_one.degrade_adc(),
            pins.supply.degrade_adc(),
            pins.temperature.degrade_adc(),
        ]
        .map(|input| (input, SAMPLE));
        let ring = converter.into_ring_buffered(
            channel,
            &mut memory.readings,
            &mut memory.slot,
            Irqs,
            sequence.into_iter(),
            None,
        );
        (Self(ring), Surge::new(watchdog))
    }

    /// Stop the converter until the next frame is asked for.
    pub fn stop(&mut self) {
        self.0.stop();
        // The converter begins with its first input again, so the DMA has to
        // begin with the first place.
        pac::DMA1.ch(CHANNEL).ndtr().write(|left| left.set_ndt(ROOM.saturating_cast()));
        self.0.clear();
    }
}

/// Give the readings of a scan their names.
const fn to_scan(levels: [Level; INPUTS]) -> Scan {
    let [hall_one, pressure_a, pressure_b, hall_two, current_two, current_one, supply, temperature] = levels;
    Scan {
        currents: Legs { one: current_one, two: current_two },
        halls: Legs { one: hall_one, two: hall_two },
        pressures: Legs { one: pressure_a, two: pressure_b },
        supply,
        temperature,
    }
}
