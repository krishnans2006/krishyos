use core::arch::global_asm;

global_asm!(include_str!("asm/start.s")); // Entrypoint
global_asm!(include_str!("asm/see.s")); // SEE (Minimal SBI implementation)
