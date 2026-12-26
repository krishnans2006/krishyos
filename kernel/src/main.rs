#![no_std]
#![no_main]

mod devices;
mod drivers;
mod panic;
mod trap;

use crate::devices::UART0;
use core::{arch::global_asm, hint::spin_loop};

global_asm!(include_str!("asm/start.s")); // Entrypoint
global_asm!(include_str!("asm/see.s")); // SEE (Minimal SBI)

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
