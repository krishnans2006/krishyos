use crate::thread::Context;
use core::{arch::global_asm, mem::offset_of};

global_asm!(include_str!("asm/start.s")); // Entrypoint
global_asm!(include_str!("asm/see.s")); // SEE (Minimal SBI implementation)
global_asm!(
    include_str!("asm/thread.s"),
    ra = const offset_of!(Context, ra),
    sp = const offset_of!(Context, sp),
    s = const offset_of!(Context, s),
);
