use crate::{devices::UART0, hart, thread::SCHEDULER};
use core::{fmt::Write as _, hint::spin_loop, panic::PanicInfo};
use riscv::interrupt;

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    interrupt::disable();

    // We may be panicking before the hart record is initialized, so use try_me()
    let current = hart::try_me();

    // If we panicked while holding the scheduler lock, we need to force unlock it
    // Or else, we might deadlock when trying to acquire the UART lock later
    // Why is this an issue?
    // - The lock order is always data (UART) then waiters then scheduler
    // - If everything follows this order, we won't deadlock
    // - But if we acquired just the scheduler lock and then panicked,
    //   we are basically acquiring scheduler then data which is wrong
    if current.is_some_and(|current| SCHEDULER.owner() == Some(current)) {
        unsafe { SCHEDULER.force_unlock() };
    }

    // This is a hack to handle the case where we panic while holding the UART state lock
    // We use Uart::force to bypass the lock and write directly to the UART registers
    // But only if the current hart owns the lock (otherwise we should wait)
    let lock = UART0.state_lock();
    let print_fn = || unsafe {
        UART0.force(|uart| {
            let _ = writeln!(uart, "{info}");
        });
    };

    if current.is_some_and(|current| lock.owner() == Some(current)) {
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
