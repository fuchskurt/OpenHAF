//! Buzzer whose tones begin and end softly: two DMA channels give a new period
//! and a new width of the pulse each ms.
#![expect(unsafe_code, reason = "the DMA writes into two registers of the timer")]

use crate::{
    board::{
        Irqs,
        memory::{TONE, Tones},
    },
    logic::score::{Note, pulses},
};
use embassy_futures::join::join;
use embassy_stm32::{
    Peri,
    dma::{self, TransferOptions},
    gpio::OutputType,
    pac,
    peripherals::{DMA1_CH2, DMA1_CH3, PA5, TIM2, TIM6, TIM7},
    rcc,
    time::Hertz,
    timer::{
        UpDma,
        low_level::{CountingMode, RoundTo, Timer},
        simple_pwm::{PwmPin, SimplePwm},
    },
};
use embassy_time::{Duration, with_timeout};

/// Frequency without a tone.
const REST: Hertz = Hertz::khz(4);

/// Time between two values of the tables.
const STEP: Hertz = Hertz::khz(1);

/// Longest time of a tone, whose tables have room for 1024 ms.
const LIMIT: Duration = Duration::from_millis(1_200);

/// Parts of the chip for the buzzer.
pub struct Parts {
    /// Channels for the periods and for the widths.
    pub channels: (Peri<'static, DMA1_CH2>, Peri<'static, DMA1_CH3>),
    /// Clocks of both channels.
    pub clocks:   (Peri<'static, TIM7>, Peri<'static, TIM6>),
    /// Buzzer.
    pub pin:      Peri<'static, PA5>,
    /// Timer of the pulses.
    pub timer:    Peri<'static, TIM2>,
}

/// Buzzer.
pub struct Buzzer {
    /// Channels for the periods and for the widths, with their requests.
    channels: [(dma::Channel<'static>, dma::Request); 2],
    /// Clocks of both channels.
    clocks:   (Timer<'static, TIM7>, Timer<'static, TIM6>),
    /// Pulses.
    pwm:      SimplePwm<'static, TIM2>,
    /// Tables.
    tones:    &'static mut Tones,
}

impl Buzzer {
    /// Create a silent buzzer.
    pub fn new(parts: Parts, tones: &'static mut Tones) -> Self {
        let Parts { channels: (periods, widths), clocks: (first, second), pin, timer } = parts;
        let own = PwmPin::new(pin, OutputType::PushPull);
        let mut pwm = SimplePwm::new(timer, Some(own), None, None, None, REST, CountingMode::EdgeAlignedUp);
        pwm.ch1().set_duty_cycle_fully_off();
        pwm.ch1().enable();
        // New values hold from the next pulse on.
        pac::TIM2.cr1().modify(|control| control.set_arpe(true));
        pac::TIM2.ccmr_output(0).modify(|mode| mode.set_ocpe(0, true));
        let clocks = (Timer::new(first), Timer::new(second));
        clocks.0.set_frequency(STEP, RoundTo::Slower);
        clocks.1.set_frequency(STEP, RoundTo::Slower);
        let requests = [UpDma::<TIM7>::request(&*periods), UpDma::<TIM6>::request(&*widths)];
        let [first_request, second_request] = requests;
        Self {
            channels: [
                (dma::Channel::new(periods, Irqs), first_request),
                (dma::Channel::new(widths, Irqs), second_request),
            ],
            clocks,
            pwm,
            tones,
        }
    }

    /// Make the `notes`, the loudest part with this share of the period in
    /// percent. It is silent again if this is dropped.
    pub async fn play(&mut self, notes: &[Note], percent: u32) {
        let Tones { ref mut periods, ref mut widths } = *self.tones;
        let mut count = 0_usize;
        let all = pulses(notes, rcc::frequency::<TIM2>().0, percent).take(TONE.saturating_sub(1));
        for ((period, width), pulse) in periods.iter_mut().zip(widths.iter_mut()).zip(all) {
            (*period, *width) = (pulse.period, pulse.width);
            count = count.saturating_add(1);
        }
        // The last width is none.
        if let Some(last) = widths.get_mut(count) {
            *last = 0;
        }
        let end = count.saturating_add(1);
        let (Some(own_periods), Some(own_widths)) = (periods.get(..count), widths.get(..end)) else { return };
        if own_periods.is_empty() {
            return;
        }
        let _silence = Silence;
        let [(ref mut first, first_request), (ref mut second, second_request)] = self.channels;
        let options = TransferOptions::default();
        // SAFETY: the register takes a word, and the table stays until the
        // transfer is dropped.
        let first_end = unsafe { first.write(first_request, own_periods, pac::TIM2.arr().as_ptr(), options) };
        // SAFETY: as before.
        let second_end = unsafe { second.write(second_request, own_widths, pac::TIM2.ccr(0).as_ptr(), options) };
        self.clocks.0.enable_update_dma(true);
        self.clocks.1.enable_update_dma(true);
        self.clocks.0.start();
        self.clocks.1.start();
        let _has_ended = with_timeout(LIMIT, join(first_end, second_end)).await;
        self.clocks.0.stop();
        self.clocks.1.stop();
        self.pwm.ch1().set_duty_cycle_fully_off();
    }
}

/// Makes the buzzer silent at its end.
struct Silence;

impl Drop for Silence {
    fn drop(&mut self) { pac::TIM2.ccr(0).write_value(0); }
}
