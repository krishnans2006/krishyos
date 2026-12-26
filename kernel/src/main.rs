#![no_std]
#![no_main]

mod asm;
mod devices;
mod drivers;
mod panic;
mod trap;

use crate::devices::UART0;
use core::hint::spin_loop;

#[riscv_rt::entry]
fn main() -> ! {
    UART0.write_line(b"Test ;)");

    // Quick test of traps/exceptions/panic handler
    unsafe {
        riscv::asm::ebreak();
    }

    loop {
        spin_loop();
    }
}
