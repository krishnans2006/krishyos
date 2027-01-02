use crate::{debug::debug, thread::HartThreads};
use core::{mem::MaybeUninit, num::NonZeroUsize};
use riscv::{HartIdNumber, register::sscratch};
use riscv_peripheral::aclint::{mswi::MSIP, sswi::SETSSIP};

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

impl Hart {
    pub(crate) const ALL: [Self; HART_COUNT] = [Self::Hart0, Self::Hart1, Self::Hart2, Self::Hart3];
}

const MSIP_BASE: usize = 0x0200_0000;
const SSWI_BASE: usize = 0x02f0_0000;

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

pub(crate) fn boot_peers() {
    let current = me();
    debug!("Hart {}: Is starting other harts...", current.number());

    // Trigger a machine software interrupt on each peer hart
    // MSIP registers are located at 0x0200_0000 + 4 * hart_id
    // These registers aren't CSRs (!), we can use the MSIP struct
    for hart in Hart::ALL {
        if hart != current {
            unsafe { MSIP::new(MSIP_BASE + 4 * hart.number()) }.pend();
        }
    }
}

pub(crate) fn wake_peers() {
    let current = me();

    // Trigger a supervisor software interrupt on each peer hart
    // This can be done through M-mode (mip.SSIP) or a separate device (SSWI)
    // We use SSWI since it's easier
    // SSWI registers are located at 0x02f0_0000 + 4 * hart_id
    for hart in Hart::ALL {
        if hart != current {
            unsafe { SETSSIP::new(SSWI_BASE + 4 * hart.number()) }.pend();
        }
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

pub(crate) fn try_me() -> Option<Hart> {
    let state = sscratch::read() as *const HartState;
    if state.is_null() {
        return None;
    }
    Some(unsafe { (*state).hart })
}
