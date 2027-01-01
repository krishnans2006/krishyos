use crate::{devices::UART0, hart};
use core::{fmt::Write as _, hint::spin_loop, panic::PanicInfo};
use riscv::interrupt;

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    interrupt::disable();

    // This is a hack to handle the case where we panic while holding the UART state lock
    // We use Uart::force to bypass the lock and write directly to the UART registers
    // But only if the current hart owns the lock (otherwise we should wait)
    let lock = UART0.state_lock();
    let print_fn = || unsafe {
        UART0.force(|uart| {
            let _ = writeln!(uart, "{info}");
        });
    };

    // We may be panicking before the hart record is initialized, so use try_me()
    if hart::try_me().is_some_and(|current| lock.owner() == Some(current)) {
        // Yep, we owned the lock before we panicked, so bypass it
        print_fn();
    } else {
        // Either we are in early boot (so we didn't own the lock)
        // or a different hart owns the lock
        // In either case, wait for the lock like normal
        lock.with(|_| print_fn());
    }

    loop {
        spin_loop();
    }
}
