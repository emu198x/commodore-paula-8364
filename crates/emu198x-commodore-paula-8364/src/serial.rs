//! Paula's serial port, clocked one colour clock at a time.
//!
//! The Amiga Hardware Reference Manual (chapter 8, "Serial Input/Output
//! Interface") gives the shape: SERDAT is a holding word in front of a shift
//! register, both directions run at SERPER + 1 colour clocks a bit, and the
//! transmitter adds the start bit and shifts until no 1 bits are left.

use serde::{Deserialize, Serialize};

/// Colour clocks from the holding word emptying to the TBE request.
const TBE_REQUEST_DELAY_CCK: u8 = 2;

/// What one colour clock of the serial port finished.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SerialEvents {
    /// The holding word has moved into the shift register.
    pub transmit_buffer_empty: bool,
    /// A whole word, stop bit included, has arrived.
    pub received: Option<u16>,
}

/// The serial port's words in flight and the levels on its pins.
///
/// It sits outside [`Paula8364`](crate::Paula8364)'s own serialised form,
/// which predates it, so a saved state has to carry it alongside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerialPort {
    /// A SERDAT write that reaches the holding word on the next colour clock.
    written: Option<u16>,
    /// The holding word. Zero is empty: writing zero sends nothing.
    holding: u16,
    /// The shift register, start bit included. Zero is empty.
    transmit_shift: u32,
    transmit_countdown: u16,
    transmit_request_delay: u8,
    rxd: bool,
    receiving: bool,
    receive_shift: u16,
    receive_bits: u8,
    receive_countdown: u32,
}

impl Default for SerialPort {
    fn default() -> Self {
        Self {
            written: None,
            holding: 0,
            transmit_shift: 0,
            transmit_countdown: 0,
            transmit_request_delay: 0,
            // An idle line is high, and so is an unplugged one.
            rxd: true,
            receiving: false,
            receive_shift: 0,
            receive_bits: 0,
            receive_countdown: 0,
        }
    }
}

impl SerialPort {
    pub(crate) fn write(&mut self, word: u16) {
        self.written = Some(word);
    }

    pub(crate) const fn holding_empty(&self) -> bool {
        self.holding == 0
    }

    pub(crate) const fn shift_empty(&self) -> bool {
        self.transmit_shift == 0
    }

    /// The level the transmitter drives, before UARTBRK.
    pub(crate) const fn txd(&self) -> bool {
        self.transmit_shift == 0 || self.transmit_shift & 1 != 0
    }

    pub(crate) const fn rxd(&self) -> bool {
        self.rxd
    }

    /// Drive the RXD pin. A fall while no word is arriving is a start bit.
    pub(crate) fn set_rxd(&mut self, high: bool, bit_cck: u16) {
        if self.rxd && !high && !self.receiving {
            self.receiving = true;
            self.receive_shift = 0;
            self.receive_bits = 0;
            // The middle of the first data bit, a bit and a half away.
            self.receive_countdown = u32::from(bit_cck) + u32::from(bit_cck.div_ceil(2));
        }
        self.rxd = high;
    }

    const fn idle(&self) -> bool {
        self.written.is_none()
            && self.transmit_shift == 0
            && self.transmit_request_delay == 0
            && !self.receiving
    }

    /// Run one colour clock.
    #[inline]
    pub(crate) fn tick(&mut self, bit_cck: u16, data_bits: u8) -> SerialEvents {
        if self.idle() {
            return SerialEvents::default();
        }
        SerialEvents {
            transmit_buffer_empty: self.tick_transmitter(bit_cck),
            received: self.tick_receiver(bit_cck, data_bits),
        }
    }

    fn tick_transmitter(&mut self, bit_cck: u16) -> bool {
        let mut request = false;
        if self.transmit_request_delay != 0 {
            self.transmit_request_delay -= 1;
            request = self.transmit_request_delay == 0;
        }
        if self.transmit_shift != 0 {
            self.transmit_countdown -= 1;
            if self.transmit_countdown == 0 {
                self.transmit_shift >>= 1;
                self.transmit_countdown = bit_cck;
            }
        }
        if let Some(word) = self.written.take() {
            self.holding = word;
        }
        if self.transmit_shift == 0 && self.holding != 0 {
            // The start bit goes out ahead of bit 0.
            self.transmit_shift = u32::from(self.holding) << 1;
            self.holding = 0;
            self.transmit_countdown = bit_cck;
            self.transmit_request_delay = TBE_REQUEST_DELAY_CCK;
        }
        request
    }

    fn tick_receiver(&mut self, bit_cck: u16, data_bits: u8) -> Option<u16> {
        if !self.receiving {
            return None;
        }
        self.receive_countdown -= 1;
        if self.receive_countdown != 0 {
            return None;
        }
        self.receive_shift |= u16::from(self.rxd) << self.receive_bits;
        self.receive_bits += 1;
        self.receive_countdown = u32::from(bit_cck);
        // The stop bit follows the data and lands in the bit above it.
        if self.receive_bits <= data_bits {
            return None;
        }
        self.receiving = false;
        Some(self.receive_shift)
    }
}
