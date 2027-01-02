use riscv::{
    interrupt::{Exception, ExceptionNumber, Interrupt, InterruptNumber},
    register::{scause as csr_scause, sepc as csr_sepc, stval as csr_stval},
};
use riscv_rt::TrapFrame;

// The default exception and interrupt handlers
// These are overridden for specific exceptions/interrupts throughout the kernel
// (e.g., plic.rs for external interrupts)

#[unsafe(export_name = "ExceptionHandler")]
extern "C" fn exception_handler(_frame: &TrapFrame) {
    let code = csr_scause::read().code();
    let cause = Exception::from_number(code).ok();
    let pc = csr_sepc::read();
    let stval = csr_stval::read();

    panic!("Unhandled S-mode exception {code} ({cause:?}) at {pc:#x}, stval={stval:#x}");
}

#[unsafe(export_name = "DefaultHandler")]
extern "C" fn interrupt_handler() {
    let code = csr_scause::read().code();
    let cause = Interrupt::from_number(code).ok();
    let pc = csr_sepc::read();

    panic!("Unhandled S-mode interrupt {code} ({cause:?}) at {pc:#x}");
}
