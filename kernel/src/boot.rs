use crate::devices::UART0;
use core::{fmt::Write, mem::MaybeUninit, num::NonZeroUsize};
use riscv::register::sscratch;
use riscv_peripheral::aclint::mswi::MSIP;

const HART_COUNT: usize = 4;
const MSIP_BASE: usize = 0x0200_0000;

#[repr(C)]
pub(crate) struct Hart {
    pub(crate) id: usize,
    // If in U-mode, this is the kernel sp, otherwise it's None
    pub(crate) kernel_sp: Option<NonZeroUsize>,
}

// An octopus has many hearts
// This is basically just a cputab
static mut OCTOPUS: [MaybeUninit<Hart>; HART_COUNT] = [const { MaybeUninit::uninit() }; HART_COUNT];

pub(crate) fn wake_harts() {
    let _ = writeln!(&UART0, "Hart 0 is starting other harts...");

    // We want to trigger a machine software interrupt on harts 1, 2, 3
    // MSIP registers are located at 0x0200_0000 + 4 * hart_id
    // These registers aren't CSRs (!), we can use the MSIP struct
    // There's a nicer way to do this using hart numbers but whatever
    for hart_id in 1..HART_COUNT {
        unsafe { MSIP::new(MSIP_BASE + 4 * hart_id) }.pend();
    }
}

// Only call once, from the same hart as hart_id (can't call on behalf of another hart)
pub(crate) unsafe fn init_hart(hart_id: usize) {
    unsafe {
        // Get raw pointer to the hart record
        let slot_ptr = &raw mut OCTOPUS[hart_id];

        // Initialize the hart record
        (*slot_ptr).write(Hart {
            id: hart_id,
            kernel_sp: None,
        });

        // This is the first and only time we write to sscratch
        // It will always point to the hart record for the current hart
        // Writing this multiple times would be very bad
        // (would break static lifetime guarantees for hart records)
        sscratch::write(slot_ptr as usize);
    }
}

pub(crate) fn my_hart() -> &'static Hart {
    let hart = sscratch::read() as *const Hart;

    unsafe { hart.as_ref() }.expect("hart record not initialized")
}
