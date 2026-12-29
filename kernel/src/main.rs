#![no_std]
#![no_main]

mod asm;
mod boot;
mod devices;
mod drivers;
mod locks;
mod panic;
mod plic;
mod trap;

use crate::{
    devices::UART0,
    drivers::{Read, Write},
};
use core::fmt::Write as _;

#[riscv_rt::entry]
fn main(hart_id: usize) -> ! {
    // Only called here, and only for the current hart
    unsafe { boot::init_hart(hart_id) };
    plic::init_hart(hart_id);

    let _ = writeln!(&UART0, "Hart {hart_id} is up!");

    if hart_id == 0 {
        boot::wake_harts();
    }

    if boot::my_hart().id == 1 {
        // Just for fun, a quick UART test
        // Just relay input to output
        let mut uart = &UART0;
        let mut byte = [0];
        loop {
            uart.read(&mut byte);
            let _ = uart.write_byte(byte[0]);
        }
    }

    loop {
        riscv::asm::wfi();
    }
}
