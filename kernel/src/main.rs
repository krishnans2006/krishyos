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
    boot::{Hart, my_hart},
    devices::UART0,
    drivers::{Read, Write},
};
use core::fmt::Write as _;
use riscv::HartIdNumber;

#[riscv_rt::entry]
fn main(hart_id: usize) -> ! {
    let hart = Hart::from_number(hart_id).expect("invalid hart ID");

    // Only called here, and only for the current hart
    unsafe { boot::init_hart(hart) };

    // Interrupts are enabled past this point
    plic::init_hart(hart);

    let _ = writeln!(&UART0, "Hart {hart_id} is up!");

    if hart == Hart::Hart0 {
        boot::wake_harts();
    }

    if my_hart() == Hart::Hart1 {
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
