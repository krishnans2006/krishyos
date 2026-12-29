use super::{Read, Write};
use crate::{
    devices::PlicSource,
    hart::Hart,
    locks::IsrSpinLock,
    plic::{self, InterruptHandler},
    ringbuf::RingBuf,
};
use core::{fmt, fmt::Result, hint::spin_loop};

// NS16550 UART register offsets and bitmasks
const RBR: usize = 0;
const THR: usize = 0;
const IER: usize = 1;
const LCR: usize = 3;
const LSR: usize = 5;
const IER_RX: u8 = 1 << 0;
const IER_TX: u8 = 1 << 1;
const LSR_DR: u8 = 1 << 0;
const LSR_THRE: u8 = 1 << 5;

pub(crate) struct BaseUart {
    base: usize,
}

impl BaseUart {
    fn read_register(&self, offset: usize) -> u8 {
        let register = (self.base + offset) as *const u8;
        unsafe { register.read_volatile() }
    }

    fn write_register(&self, offset: usize, value: u8) {
        let register = (self.base + offset) as *mut u8;
        unsafe { register.write_volatile(value) };
    }

    fn has_status(&self, lsr_mask: u8) -> bool {
        self.read_register(LSR) & lsr_mask != 0
    }

    fn wait_for(&self, lsr_mask: u8) {
        while !self.has_status(lsr_mask) {
            spin_loop();
        }
    }

    fn write_polled(&self, byte: u8) {
        self.wait_for(LSR_THRE);
        self.write_register(THR, byte);
    }
}

impl Read for BaseUart {
    fn read(&self, buf: &mut [u8]) -> usize {
        if buf.is_empty() {
            return 0;
        }

        self.wait_for(LSR_DR);
        for (i, slot) in buf.iter_mut().enumerate() {
            if i != 0 && !self.has_status(LSR_DR) {
                return i;
            }
            *slot = self.read_register(RBR);
        }
        buf.len()
    }
}

impl Write for BaseUart {
    fn write_byte(&mut self, byte: u8) -> Result {
        self.write_polled(byte);
        Ok(())
    }
}

impl fmt::Write for BaseUart {
    fn write_str(&mut self, text: &str) -> Result {
        for byte in text.bytes() {
            self.write_polled(byte);
        }
        Ok(())
    }
}

struct UartState {
    uart: BaseUart,
    rx: RingBuf<u8, 64>,
    tx: RingBuf<u8, 64>,
}

impl UartState {
    fn update_interrupts(&self) {
        let rx = if self.rx.is_full() { 0 } else { IER_RX };
        let tx = if self.tx.is_empty() { 0 } else { IER_TX };
        self.uart.write_register(IER, rx | tx);
    }
}

pub(crate) struct Uart {
    state: IsrSpinLock<UartState>,
    plic_source: PlicSource,
}

impl Uart {
    pub const unsafe fn new(base: usize, plic_source: PlicSource) -> Self {
        Self {
            state: IsrSpinLock::new(UartState {
                uart: BaseUart { base },
                rx: RingBuf::new(),
                tx: RingBuf::new(),
            }),
            plic_source,
        }
    }

    pub(crate) fn init(&'static self, hart: Hart) {
        plic::register_handler(self.plic_source, self, hart);

        self.state.with(|state| {
            state.uart.write_register(LCR, 0x03); // 8N1, DLAB=0
            state.update_interrupts();
        });
    }

    pub(crate) fn direct<R>(&self, f: impl FnOnce(&mut BaseUart) -> R) -> R {
        // Basically, disable the interrupt-based behavior and provide
        // a function with direct access to polling-based UART operations

        // First, we enter a critical section with interrupts disabled
        self.state.with(|state| {
            // Disable interrupts at the UART so other harts aren't affected
            let ier_old = state.uart.read_register(IER);
            state.uart.write_register(IER, 0);

            // Use polling to flush the tx buffer
            while let Some(byte) = state.tx.pop() {
                state.uart.write_polled(byte);
            }

            // Run the closure with direct access
            let result = f(&mut state.uart);

            // Restore the UART interrupt state (but tx is empty now)
            state.uart.write_register(IER, ier_old & !IER_TX);

            result
        })
    }
}

impl InterruptHandler for Uart {
    fn on_interrupt(&self) {
        self.state.with(|state| {
            let status = state.uart.read_register(LSR);

            // Try to read from the UART
            if status & LSR_DR != 0 && !state.rx.is_full() {
                state.rx.push(state.uart.read_register(RBR));
            }

            // Try to write to the UART
            if status & LSR_THRE != 0 {
                let next_byte = state.tx.pop();

                if let Some(byte) = next_byte {
                    state.uart.write_register(THR, byte);
                }
            }

            state.update_interrupts();
        });
    }
}

impl Read for Uart {
    fn read(&self, buf: &mut [u8]) -> usize {
        if buf.is_empty() {
            return 0;
        }

        loop {
            // Try to read from rx buffer
            let read = self.state.with(|state| {
                let read = state.rx.read(buf);
                if read != 0 {
                    state.update_interrupts();
                }
                read
            });

            // We read at least one byte, so we're good
            if read != 0 {
                return read;
            }

            // Wait for an interrupt (only way the situation changes)
            spin_loop();
        }
    }
}

impl Write for &Uart {
    fn write_byte(&mut self, byte: u8) -> Result {
        loop {
            // Try to add the byte to tx buffer
            let queued = self.state.with(|state| {
                if state.tx.push(byte) {
                    state.update_interrupts();
                    true
                } else {
                    false
                }
            });

            // Did it!
            if queued {
                return Ok(());
            }

            spin_loop();
        }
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
