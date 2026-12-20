#![no_std]
#![no_main]

mod drivers;

use core::{arch::global_asm, hint::spin_loop, panic::PanicInfo};

use crate::drivers::uart::Uart;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

// Entrypoint + set up stack pointer
global_asm!(include_str!("start.s"), main = sym main);

extern "C" fn main() -> ! {
    let uart0 = unsafe { Uart::new(0x1000_0000) };
    uart0.write_line(b"Test ;)");

    loop {
        spin_loop();
    }
}
