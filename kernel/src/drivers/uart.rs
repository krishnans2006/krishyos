use core::hint::spin_loop;

// NS16550 UART register offsets and bitmasks
const RBR: usize = 0;
const THR: usize = 0;
const LSR: usize = 5;
const LSR_DR: u8 = 1 << 0;
const LSR_THRE: u8 = 1 << 5;

pub(crate) struct Uart {
    base: usize,
}

impl Uart {
    /// # Safety
    /// base must be a valid MMIO address for a UART device that is not shared
    pub const unsafe fn new(base: usize) -> Self {
        Self { base }
    }

    fn wait_for(&self, lsr_mask: u8) {
        let lsr = (self.base + LSR) as *const u8;
        while unsafe { lsr.read_volatile() & lsr_mask == 0 } {
            spin_loop();
        }
    }

    pub fn read_byte(&self) -> u8 {
        self.wait_for(LSR_DR);
        let rbr = (self.base + RBR) as *const u8;
        unsafe { rbr.read_volatile() }
    }

    pub fn write_byte(&self, byte: u8) {
        self.wait_for(LSR_THRE);
        let thr = (self.base + THR) as *mut u8;
        unsafe { thr.write_volatile(byte) }
    }

    #[allow(dead_code)]
    pub fn read_line(&self, buf: &mut [u8]) -> usize {
        let mut i = 0;

        while i < buf.len() {
            let byte = self.read_byte();
            if byte == b'\n' {
                break;
            }
            buf[i] = byte;
            i += 1;
        }

        i
    }

    pub fn write_line(&self, buf: &[u8]) {
        for &byte in buf {
            self.write_byte(byte);
        }
        self.write_byte(b'\n');
    }
}

impl core::fmt::Write for &Uart {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        for byte in text.bytes() {
            self.write_byte(byte);
        }
        Ok(())
    }
}
