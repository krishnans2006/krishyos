#![no_std]
#![no_main]

mod asm;
mod debug;
mod devices;
mod drivers;
mod hart;
mod locks;
mod panic;
mod plic;
mod ringbuf;
mod thread;
mod trap;

use crate::{
    devices::{UART0, UART1},
    drivers::{Read, Write},
    hart::Hart,
};
use core::fmt::Write as _;
use riscv::HartIdNumber;

#[riscv_rt::entry]
fn main(hart_id: usize) -> ! {
    let hart = Hart::from_number(hart_id).expect("invalid hart ID");

    // Only called here, and only for the current hart
    unsafe { hart::init(hart) };

    // Interrupts are enabled past this point
    plic::init_hart(hart);

    if hart == Hart::Hart0 {
        UART0.init(hart);
        UART1.init(hart);
    }

    UART0.direct(|uart| {
        let _ = writeln!(uart, "Hart {hart_id} is up!");
    });

    if hart == Hart::Hart0 {
        hart::wake_others();

        thread::spawn(|| {
            let mut uart = &UART0;
            let mut byte = [0];
            loop {
                uart.read(&mut byte);
                let _ = uart.write_byte(byte[0]);
                thread::yield_now();
            }
        })
        .expect("no thread slot for UART echo");
    }

    // Idle thread for this hart
    unsafe { thread::idle() }
}
