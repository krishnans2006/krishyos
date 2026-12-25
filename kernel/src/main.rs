#![no_std]
#![no_main]

mod devices;
mod drivers;
mod trap;

use crate::devices::UART0;
use core::{arch::global_asm, hint::spin_loop, panic::PanicInfo};

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

// Assembly!
global_asm!(include_str!("asm/start.s"), main = sym main); // Entrypoint
global_asm!(include_str!("asm/see.s")); // Supervisor Execution Environment
global_asm!(include_str!("asm/trap.s"), handle_smode_trap = sym trap::handle_smode_trap);

extern "C" fn main() -> ! {
    UART0.write_line(b"Test ;)");

    loop {
        spin_loop();
    }
}
