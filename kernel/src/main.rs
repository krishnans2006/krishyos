#![no_std]
#![no_main]

mod drivers;
mod trap;

use crate::drivers::uart::Uart;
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
    let uart0 = unsafe { Uart::new(0x1000_0000) };
    uart0.write_line(b"Test ;)");

    loop {
        spin_loop();
    }
}
