#[repr(C)]
pub struct trap_frame {
    a0: usize,
    a1: usize,
    a2: usize,
    a3: usize,
    a4: usize,
    a5: usize,
    a6: usize,
    a7: usize,

    t0: usize,
    t1: usize,
    t2: usize,
    t3: usize,
    t4: usize,
    t5: usize,
    t6: usize,

    s1: usize,
    s2: usize,
    s3: usize,
    s4: usize,
    s5: usize,
    s6: usize,
    s7: usize,
    s8: usize,
    s9: usize,
    s10: usize,
    s11: usize,

    ra: *const usize,
    sp: *const usize,
    gp: *const usize,
    tp: *const usize,

    sstatus: usize,
    instret: usize,
    fp: *const usize,
    sepc: *const usize,
}

const INTERRUPT_BIT: usize = 1usize << (usize::BITS - 1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Exception {
    InstructionAddressMisaligned,
    InstructionAccessFault,
    IllegalInstruction,
    Breakpoint,
    LoadAddressMisaligned,
    LoadAccessFault,
    StoreAmoAddressMisaligned,
    StoreAmoAccessFault,
    UserEcall,
    SupervisorEcall,
    InstructionPageFault,
    LoadPageFault,
    StoreAmoPageFault,
    SoftwareCheck,
    HardwareError,
    Other(usize),
}

impl Exception {
    const fn from_code(code: usize) -> Self {
        match code {
            0 => Self::InstructionAddressMisaligned,
            1 => Self::InstructionAccessFault,
            2 => Self::IllegalInstruction,
            3 => Self::Breakpoint,
            4 => Self::LoadAddressMisaligned,
            5 => Self::LoadAccessFault,
            6 => Self::StoreAmoAddressMisaligned,
            7 => Self::StoreAmoAccessFault,
            8 => Self::UserEcall,
            9 => Self::SupervisorEcall,
            12 => Self::InstructionPageFault,
            13 => Self::LoadPageFault,
            15 => Self::StoreAmoPageFault,
            18 => Self::SoftwareCheck,
            19 => Self::HardwareError,
            _ => Self::Other(code),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Interrupt {
    SupervisorSoftware,
    SupervisorTimer,
    SupervisorExternal,
    LocalCounterOverflow,
    Other(usize),
}

impl Interrupt {
    const fn from_code(code: usize) -> Self {
        match code {
            1 => Self::SupervisorSoftware,
            5 => Self::SupervisorTimer,
            9 => Self::SupervisorExternal,
            13 => Self::LocalCounterOverflow,
            _ => Self::Other(code),
        }
    }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn handle_smode_trap(
    scause: usize,
    raw_frame: *mut trap_frame,
    stval: usize,
) {
    let frame = unsafe { &mut *raw_frame };
    let code = scause & !INTERRUPT_BIT;

    if scause & INTERRUPT_BIT != 0 {
        // Handle interrupt
        handle_smode_interrupt(Interrupt::from_code(code), frame);
    } else {
        // Handle exception
        handle_smode_exception(Exception::from_code(code), frame, stval);
    }
}

fn handle_smode_interrupt(interrupt: Interrupt, frame: &mut trap_frame) {
    let pc = frame.sepc.addr();
    panic!("Unhandled S-mode interrupt {interrupt:?} at {pc:#x}");
}

fn handle_smode_exception(exception: Exception, frame: &mut trap_frame, stval: usize) {
    let pc = frame.sepc.addr();
    panic!("Unhandled S-mode exception {exception:?} at {pc:#x}, stval={stval:#x}");
}
