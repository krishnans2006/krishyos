use super::{Read, Write};
use crate::devices::PlicSource;
use core::{fmt, fmt::Result, hint::spin_loop};

// NS16550 UART register offsets and bitmasks
const RBR: usize = 0;
const THR: usize = 0;
const LSR: usize = 5;
const LSR_DR: u8 = 1 << 0;
const LSR_THRE: u8 = 1 << 5;

pub(crate) struct Uart {
    base: usize,
    #[expect(dead_code)]
    plic_source: PlicSource, // To register an interrupt handler
}

impl Uart {
    pub const unsafe fn new(base: usize, plic_source: PlicSource) -> Self {
        Self { base, plic_source }
    }

    fn has_status(&self, lsr_mask: u8) -> bool {
        let lsr = (self.base + LSR) as *const u8;
        unsafe { lsr.read_volatile() & lsr_mask != 0 }
    }

    fn wait_for(&self, lsr_mask: u8) {
        while !self.has_status(lsr_mask) {
            spin_loop();
        }
    }
}

impl Read for Uart {
    fn read(&self, buf: &mut [u8]) -> usize {
        if buf.is_empty() {
            return 0;
        }

        self.wait_for(LSR_DR);

        let rbr = (self.base + RBR) as *const u8;
        for (i, slot) in buf.iter_mut().enumerate() {
            if i != 0 && !self.has_status(LSR_DR) {
                return i;
            }
            *slot = unsafe { rbr.read_volatile() };
        }

        buf.len()
    }
}

impl Write for &Uart {
    fn write_byte(&mut self, byte: u8) -> Result {
        self.wait_for(LSR_THRE);
        let thr = (self.base + THR) as *mut u8;
        unsafe { thr.write_volatile(byte) };
        Ok(())
    }
}

impl fmt::Write for &Uart {
    fn write_str(&mut self, text: &str) -> Result {
        for byte in text.bytes() {
            self.write_byte(byte)?;
        }
        Ok(())
    }
}
