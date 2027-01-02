//! Converter for the boiler sensor and the mains voltage.

use crate::board::Irqs;
use embassy_stm32::{
    Peri,
    adc::{Adc, AdcChannel as _, Config, Oversampling, OversamplingRatio, SampleTime},
    mode::Blocking,
    peripherals::{ADC1, DMA1_CH1, PA0, PA4},
};
use embassy_time::{Duration, with_timeout};

/// Timeout of a sequence, the interval of the conversions.
const LIMIT: Duration = Duration::from_millis(50);

/// Shift of the sum of 16 conversions with 12 bits, which keeps all its bits.
/// An erratum of the chip sets the resolution back to 12 bits when the running
/// converter is configured, so it stays there.
const SHIFT: u8 = 0;
/// Shift of this sum to a mean with 10 bits.
const TO_10_BITS: u32 = 6;

/// Results of a sequence.
#[derive(Clone, Copy, Debug)]
pub struct Readings {
    /// Boiler sensor, the sum of 16 conversions with 12 bits.
    pub boiler: u16,
    /// Mains voltage with 10 bits.
    pub mains:  u16,
}

/// Converter with its inputs.
pub struct Converter {
    /// Converter.
    adc:     Adc<'static, ADC1, Blocking>,
    /// Boiler sensor.
    boiler:  Peri<'static, PA4>,
    /// DMA channel.
    channel: Peri<'static, DMA1_CH1>,
    /// Mains voltage.
    mains:   Peri<'static, PA0>,
}

impl Converter {
    /// Set the converter up.
    pub fn new(
        adc: Peri<'static, ADC1>,
        channel: Peri<'static, DMA1_CH1>,
        mains: Peri<'static, PA0>,
        boiler: Peri<'static, PA4>,
    ) -> Self {
        let mut config = Config::default();
        config.oversampling = Some(Oversampling::new(OversamplingRatio::X16, SHIFT));
        Self { adc: Adc::new_blocking(adc, config), boiler, channel, mains }
    }

    /// Convert both inputs, `None` if the converter does not answer.
    pub async fn read(&mut self) -> Option<Readings> {
        let mut values = [0; 2];
        let sequence = [
            (self.mains.reborrow_adc(), SampleTime::Cycles160_5),
            (self.boiler.reborrow_adc(), SampleTime::Cycles160_5),
        ];
        let conversion = self.adc.read_sequence(self.channel.reborrow(), Irqs, sequence.into_iter(), None, &mut values);
        with_timeout(LIMIT, conversion).await.ok()?;
        let [mains, boiler] = values;
        Some(Readings { boiler, mains: mains.wrapping_shr(TO_10_BITS) })
    }
}
