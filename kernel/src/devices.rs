use crate::drivers::uart::Uart;

pub(crate) static UART0: Uart = unsafe { Uart::new(0x1000_0000) };
