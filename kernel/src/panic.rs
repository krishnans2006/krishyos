use crate::devices::UART0;
use core::{fmt::Write as _, hint::spin_loop, panic::PanicInfo};
use riscv::interrupt;

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    interrupt::disable();

    UART0.direct(|uart| {
        let _ = writeln!(uart, "{info}");
    });

    loop {
        spin_loop();
    }
}
