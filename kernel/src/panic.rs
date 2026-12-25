use crate::devices::UART0;
use core::{arch::asm, fmt::Write as _, hint::spin_loop, panic::PanicInfo};

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    // Disable interrupts
    unsafe { asm!("csrci sstatus, 2", options(nostack)) };

    let _ = writeln!(&UART0, "{info}");

    loop {
        spin_loop();
    }
}
