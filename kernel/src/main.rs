#![no_std]
#![no_main]

mod asm;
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
use riscv_peripheral::aclint::mswi::MSIP;

#[riscv_rt::entry]
fn main(hart_id: usize) -> ! {
    let _ = writeln!(&UART0, "Hart {hart_id} is up!");

    if hart_id == 0 {
        let _ = writeln!(&UART0, "Hart {hart_id} is starting other harts...");

        // We want to trigger a machine software interrupt on harts 1, 2, 3
        // MSIP registers are located at 0x0200_0000 + 4 * hart_id
        // These registers aren't CSRs (!), we can use the MSIP struct
        // There's a nicer way to do this using hart numbers but whatever
        for address in [0x0200_0004, 0x0200_0008, 0x0200_000c] {
            unsafe { MSIP::new(address) }.pend();
        }
    }

    if hart_id == 1 {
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
