use super::{Read, Write};
use crate::{
    devices::PlicSource,
    hart::Hart,
    locks::{IsrSpinLock, SleepLock},
    plic::{self, InterruptHandler},
    ringbuf::RingBuf,
    thread::Condition,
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

pub(crate) struct UartState {
    rx: RingBuf<u8, 64>,
    tx: RingBuf<u8, 64>,
}

impl UartState {
    fn update_interrupts(&self, uart: &BaseUart) {
        let rx = if self.rx.is_full() { 0 } else { IER_RX };
        let tx = if self.tx.is_empty() { 0 } else { IER_TX };
        uart.write_register(IER, rx | tx);
    }
}

pub(crate) struct Uart {
    uart: BaseUart,
    state: IsrSpinLock<UartState>,
    read_lock: SleepLock,
    write_lock: SleepLock,
    rx_ready: Condition<UartState>,
    tx_ready: Condition<UartState>,
    plic_source: PlicSource,
}

impl Uart {
    pub const unsafe fn new(base: usize, plic_source: PlicSource) -> Self {
        Self {
            uart: BaseUart { base },
            state: IsrSpinLock::new(UartState {
                rx: RingBuf::new(),
                tx: RingBuf::new(),
            }),
            read_lock: SleepLock::new(),
            write_lock: SleepLock::new(),
            rx_ready: Condition::new(|state| !state.rx.is_empty()),
            tx_ready: Condition::new(|state| !state.tx.is_full()),
            plic_source,
        }
    }

    pub(crate) fn init(&'static self, hart: Hart) {
        plic::register_handler(self.plic_source, self, hart);

        self.state.with(|state| {
            self.uart.write_register(LCR, 0x03); // 8N1, DLAB=0
            state.update_interrupts(&self.uart);
        });
    }

    #[allow(dead_code)]
    pub(crate) fn direct<R>(&self, f: impl FnOnce(&mut BaseUart) -> R) -> R {
        // Basically, disable the interrupt-based behavior and provide
        // a function with direct access to polling-based UART operations

        // First, we enter a critical section with interrupts disabled
        self.state.with(|state| {
            // Disable interrupts at the UART so other harts aren't affected
            let ier_old = self.uart.read_register(IER);
            self.uart.write_register(IER, 0);

            // Use polling to flush the tx buffer
            let was_full = state.tx.is_full();
            while let Some(byte) = state.tx.pop() {
                self.uart.write_polled(byte);
            }

            // Run the closure with direct access
            let result = unsafe { self.force(f) };

            // Restore the UART interrupt state (but tx is empty now)
            self.uart.write_register(IER, ier_old & !IER_TX);
            if was_full {
                self.tx_ready.broadcast();
            }

            result
        })
    }

    pub(crate) fn state_lock(&self) -> &IsrSpinLock<UartState> {
        &self.state
    }

    // The caller must guarantee safe access to the UART!
    // This could look like holding the state lock,
    // or being the only hart alive with interrupts disabled
    pub(crate) unsafe fn force<R>(&self, f: impl FnOnce(&mut BaseUart) -> R) -> R {
        f(&mut BaseUart {
            base: self.uart.base,
        })
    }

    // Run the closure with the read lock held
    // A custom reader is used, which implements Read without re-acquiring the lock
    pub(crate) fn with_reader<R>(&self, f: impl FnOnce(&dyn Read) -> R) -> R {
        self.read_lock.with(|| f(&UartReader(self)))
    }

    // Similarly, run the closure with the write lock held
    pub(crate) fn with_writer<R>(&self, f: impl FnOnce(&mut dyn Write) -> R) -> R {
        self.write_lock.with(|| f(&mut UartWriter(self)))
    }
}

impl InterruptHandler for Uart {
    fn on_interrupt(&self) {
        self.state.with(|state| {
            let status = self.uart.read_register(LSR);

            // Try to read from the UART
            if status & LSR_DR != 0 && !state.rx.is_full() {
                let was_empty = state.rx.is_empty();
                state.rx.push(self.uart.read_register(RBR));
                if was_empty {
                    self.rx_ready.broadcast();
                }
            }

            // Try to write to the UART
            if status & LSR_THRE != 0 {
                let was_full = state.tx.is_full();
                if let Some(byte) = state.tx.pop() {
                    self.uart.write_register(THR, byte);
                    if was_full {
                        self.tx_ready.broadcast();
                    }
                }
            }

            state.update_interrupts(&self.uart);
        });
    }
}

impl Read for Uart {
    fn read(&self, buf: &mut [u8]) -> usize {
        if buf.is_empty() {
            return 0;
        }

        self.with_reader(|reader| reader.read(buf))
    }

    fn read_line(&self, buf: &mut [u8]) -> usize {
        if buf.is_empty() {
            return 0;
        }

        self.with_reader(|reader| reader.read_line(buf))
    }
}

struct UartReader<'a>(&'a Uart);

impl Read for UartReader<'_> {
    fn read(&self, buf: &mut [u8]) -> usize {
        if buf.is_empty() {
            return 0;
        }

        self.0.rx_ready.with(&self.0.state, |state| {
            let read = state.rx.read(buf);
            state.update_interrupts(&self.0.uart);
            read
        })
    }
}

impl Write for &Uart {
    fn write_byte(&mut self, byte: u8) -> Result {
        self.with_writer(|writer| writer.write_byte(byte))
    }
}

impl fmt::Write for &Uart {
    fn write_str(&mut self, text: &str) -> Result {
        if text.is_empty() {
            return Ok(());
        }

        self.with_writer(|writer| writer.write_str(text))
    }

    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> Result {
        self.with_writer(|writer| writer.write_fmt(args))
    }
}

struct UartWriter<'a>(&'a Uart);

impl Write for UartWriter<'_> {
    fn write_byte(&mut self, byte: u8) -> Result {
        self.0.tx_ready.with(&self.0.state, |state| {
            state.tx.push(byte);
            state.update_interrupts(&self.0.uart);
        });
        Ok(())
    }
}

impl fmt::Write for UartWriter<'_> {
    fn write_str(&mut self, text: &str) -> Result {
        for byte in text.bytes() {
            self.write_byte(byte)?;
        }
        Ok(())
    }
}
