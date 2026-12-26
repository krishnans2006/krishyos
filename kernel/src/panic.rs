use crate::devices::UART0;
use core::{fmt::Write as _, hint::spin_loop, panic::PanicInfo};
use riscv::interrupt;

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    interrupt::disable();

    let _ = writeln!(&UART0, "{info}");

    loop {
        spin_loop();
    }
}
