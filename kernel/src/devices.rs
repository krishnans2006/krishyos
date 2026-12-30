use crate::drivers::uart::Uart;

#[riscv::pac_enum(unsafe ExternalInterruptNumber)]
#[derive(Clone, Copy)]
pub(crate) enum PlicSource {
    Virtio0 = 1,
    Virtio1 = 2,
    Virtio2 = 3,
    Virtio3 = 4,
    Virtio4 = 5,
    Virtio5 = 6,
    Virtio6 = 7,
    Virtio7 = 8,
    Rtc = 9,
    Uart0 = 10,
    Uart1 = 11,
    Uart2 = 12,
    Uart3 = 13,
    Uart4 = 14,
    Uart5 = 15,
    Uart6 = 16,
    Uart7 = 17,
    PcieA = 32,
    PcieB = 33,
    PcieC = 34,
    PcieD = 35,
}

pub(crate) static UART0: Uart = unsafe { Uart::new(0x1000_0000, PlicSource::Uart0) };
pub(crate) static UART1: Uart = unsafe { Uart::new(0x1000_0100, PlicSource::Uart1) };
