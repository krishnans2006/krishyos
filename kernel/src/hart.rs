use crate::{devices::UART0, thread::HartThreads};
use core::{fmt::Write, mem::MaybeUninit, num::NonZeroUsize};
use riscv::{HartIdNumber, register::sscratch};
use riscv_peripheral::aclint::mswi::MSIP;

#[repr(usize)]
#[riscv::pac_enum(unsafe HartIdNumber)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Hart {
    Hart0 = 0,
    Hart1 = 1,
    Hart2 = 2,
    Hart3 = 3,
}

const HART_COUNT: usize = Hart::MAX_HART_ID_NUMBER + 1;
const MSIP_BASE: usize = 0x0200_0000;

#[repr(C)]
pub(crate) struct HartState {
    pub(crate) hart: Hart,
    // If in U-mode, this is the kernel sp, otherwise it's None
    pub(crate) kernel_sp: Option<NonZeroUsize>,
    threads: HartThreads,
}

// An octopus has many hearts
// This is basically just a cputab
static mut OCTOPUS: [MaybeUninit<HartState>; HART_COUNT] =
    [const { MaybeUninit::uninit() }; HART_COUNT];

pub(crate) fn wake_others() {
    UART0.direct(|uart| {
        let _ = writeln!(uart, "Hart 0 is starting other harts...");
    });

    // We want to trigger a machine software interrupt on harts 1, 2, 3
    // MSIP registers are located at 0x0200_0000 + 4 * hart_id
    // These registers aren't CSRs (!), we can use the MSIP struct
    let other_harts = [Hart::Hart1, Hart::Hart2, Hart::Hart3];
    for hart in other_harts {
        unsafe { MSIP::new(MSIP_BASE + 4 * hart.number()) }.pend();
    }
}

// Only call once, from the same hart as hart (can't call on behalf of another hart)
pub(crate) unsafe fn init(hart: Hart) {
    unsafe {
        // Get raw pointer to the hart record
        let slot_ptr = &raw mut OCTOPUS[hart.number()];

        // Initialize the hart record
        (*slot_ptr).write(HartState {
            hart,
            kernel_sp: None,
            threads: HartThreads::new(),
        });

        // This is the first and only time we write to sscratch
        // It will always point to the hart record for the current hart
        // Writing this multiple times would be very bad
        // (would break static lifetime guarantees for hart records)
        sscratch::write(slot_ptr as usize);
    }
}

fn state() -> *mut HartState {
    let state = sscratch::read() as *mut HartState;
    assert!(!state.is_null(), "hart record not initialized");
    state
}

pub(crate) fn threads() -> *mut HartThreads {
    unsafe { &raw mut (*state()).threads }
}

pub(crate) fn me() -> Hart {
    unsafe { (*state()).hart }
}
