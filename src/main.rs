#![no_std]
#![no_main]

use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

core::arch::global_asm!(
    r#"
    .pushsection .text._start, "ax", @progbits
    .balign 4
    .globl _start
_start:
    lla sp, __stack_top
    tail {main}
    .popsection
    "#,
    main = sym main,
);

// UART0 is an NS16550 UART
const UART0_MMIO_BASE: usize = 0x1000_0000;
const UART_THR: usize = 0;
const UART_LSR: usize = 5;
const UART_LSR_THRE: u8 = 1 << 5;

extern "C" fn main() -> ! {
    // Registers are 8-bit so use u8 pointer
    let uart0_lsr = (UART0_MMIO_BASE + UART_LSR) as *const u8;
    let uart0_thr = (UART0_MMIO_BASE + UART_THR) as *mut u8;

    unsafe {
        while uart0_lsr.read_volatile() & UART_LSR_THRE == 0 {
            // Wait
            core::hint::spin_loop();
        }
        uart0_thr.write_volatile(b'!');
    }

    loop {}
}
