//! Link to the power board at SPI2, as the master without a chip select.

use crate::{
    clock::Clock,
    pins::{Pin, Pull},
};
use ecam_display::{
    exchange::{Block, LENGTH},
    time::{Clock as _, Span},
};
use embassy_stm32::pac::{
    GPIOB,
    RCC,
    SPI2,
    rcc::vals::Saisel,
    spi::vals::{Cpha, Cpol, Fthlv, Master, Mbr},
};

/// Alternate function of SPI2 at its pins.
const FUNCTION: u8 = 5;

/// Bytes that the FIFO of the receiver holds.
const FIFO: usize = 16;

/// Longest time of an exchange, which takes 0.8 ms.
const LIMIT: Span = Span::millis(3);

/// Bits of a byte, less 1.
const BITS: u8 = 7;

/// SPI2 with its pins: clock at PB13, answers at PB14 and requests at PB15.
#[derive(Debug)]
pub struct Link {
    /// Clock for the timeout.
    clock: Clock,
}

impl Link {
    /// Send a block and receive one at the same time, `None` if the SPI hangs.
    #[inline]
    pub fn exchange(&mut self, block: &Block) -> Option<Block> {
        SPI2.cr2().write(|control| control.set_tsize(LENGTH.saturating_cast()));
        SPI2.cr1().modify(|control| control.set_spe(true));
        SPI2.cr1().modify(|control| control.set_cstart(true));
        let mut answer = [0; LENGTH];
        let mut places = answer.iter_mut();
        let mut bytes = block.iter();
        let end = self.clock.now().after(LIMIT);
        let is_done = loop {
            let state = SPI2.sr().read();
            if state.rxp()
                && let Some(place) = places.next()
            {
                *place = SPI2.rxdr8().read();
            }
            // No more bytes run than the receiver holds.
            if state.txp()
                && places.len().saturating_sub(bytes.len()) < FIFO
                && let Some(&byte) = bytes.next()
            {
                SPI2.txdr8().write_value(byte);
            }
            if state.eot() && places.len() == 0 {
                break true;
            }
            if end.is_reached(self.clock.now()) {
                break false;
            }
        };
        SPI2.cr1().modify(|control| control.set_spe(false));
        SPI2.ifcr().write(|flags| {
            flags.set_eotc(true);
            flags.set_txtfc(true);
        });
        if !is_done {
            set_up();
            return None;
        }
        Some(answer)
    }

    /// Set the SPI up.
    pub(crate) fn new(clock: Clock) -> Self {
        RCC.d2ccip1r().modify(|sources| sources.set_spi123sel(Saisel::Per));
        RCC.apb1lenr().modify(|clocks| clocks.set_spi2en(true));
        let _enabled = RCC.apb1lenr().read();
        set_up();
        // A power board without supply reads as `FF`.
        for number in [13, 14, 15] {
            Pin::new(GPIOB, number).connect(FUNCTION, Pull::Up);
        }
        Self { clock }
    }
}

/// Reset the SPI, and set it up with 2 MHz and mode 3.
fn set_up() {
    RCC.apb1lrstr().modify(|resets| resets.set_spi2rst(true));
    RCC.apb1lrstr().modify(|resets| resets.set_spi2rst(false));
    SPI2.cfg1().modify(|config| {
        config.set_dsize(BITS);
        config.set_fthlv(Fthlv::OneFrame);
        config.set_mbr(Mbr::Div32);
    });
    // A master needs a high level at its own select.
    SPI2.cr1().modify(|control| control.set_ssi(true));
    SPI2.cfg2().modify(|config| {
        config.set_cpha(Cpha::SecondEdge);
        config.set_cpol(Cpol::IdleHigh);
        config.set_ssm(true);
        // The clock stays high between two exchanges.
        config.set_afcntr(true);
        config.set_master(Master::Master);
    });
}
