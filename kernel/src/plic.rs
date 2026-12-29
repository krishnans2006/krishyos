use crate::{
    boot::{Hart, my_hart},
    devices::PlicSource,
    locks::IsrSpinLock,
};
use riscv::{
    interrupt::{self, Interrupt, InterruptNumber},
    register::sie,
};
use riscv_rt::core_interrupt;

riscv_peripheral::plic_codegen!(VirtPlic, base 0x0C00_0000);
const PLIC: VirtPlic = VirtPlic::new();

// QEMU's "virt" machine has sources 0-95 (0 is reserved)
const PLIC_MAX_SOURCE: usize = 95;

// Context numbers alternate between M-mode and S-mode
#[riscv::pac_enum(unsafe HartIdNumber)]
#[derive(Clone, Copy)]
enum Context {
    Hart0 = 1,
    Hart1 = 3,
    Hart2 = 5,
    Hart3 = 7,
}

impl From<Hart> for Context {
    fn from(hart: Hart) -> Self {
        match hart {
            Hart::Hart0 => Self::Hart0,
            Hart::Hart1 => Self::Hart1,
            Hart::Hart2 => Self::Hart2,
            Hart::Hart3 => Self::Hart3,
        }
    }
}

#[riscv::pac_enum(unsafe PriorityNumber)]
#[derive(Clone, Copy)]
enum Priority {
    Default = 1,
}

pub(crate) trait InterruptHandler: Sync {
    fn on_interrupt(&self);
}

type Handler = &'static dyn InterruptHandler;
type Handlers = IsrSpinLock<[Option<Handler>; PLIC_MAX_SOURCE + 1]>;

static HANDLERS: Handlers = IsrSpinLock::new([None; PLIC_MAX_SOURCE + 1]);

pub(crate) fn init_hart(hart: Hart) {
    // Set threshold for this hart to default (0)
    // This means all interrupts will be delivered
    PLIC.ctx(Context::from(hart)).threshold().reset();

    // Enable external interrupts for this hart
    // Other files will deal with timer and software interrupts
    unsafe {
        sie::set_sext();
        interrupt::enable();
    }
}

#[allow(dead_code)]
pub(crate) fn register_handler(source: PlicSource, handler: Handler, hart: Hart) {
    let source_id = source.number();
    let enables = PLIC.ctx(Context::from(hart)).enables();

    HANDLERS.with(|handlers| {
        let slot = &mut handlers[source_id];

        assert!(
            slot.is_none(),
            "handler for PLIC source {source_id} already registered"
        );

        *slot = Some(handler);

        // Keep this in the critical section since enables.enable() is not atomic
        // At least, if we want to support one hart registering a handler for another hart
        // Which seems like it might be useful in some cases
        unsafe {
            // Set the priority and enable the interrupt for this hart
            PLIC.priorities().set_priority(source, Priority::Default);
            enables.enable(source);
        }
    });
}

#[allow(dead_code)]
pub(crate) fn unregister_handler(source: PlicSource, hart: Hart) {
    let source_id = source.number();
    let enables = PLIC.ctx(Context::from(hart)).enables();

    HANDLERS.with(|handlers| {
        let slot = &mut handlers[source_id];
        if slot.is_none() {
            return;
        }

        enables.disable(source);

        *slot = None;
    });
}

#[core_interrupt(Interrupt::SupervisorExternal)]
fn external_interrupt_handler() {
    // Claim the interrupt
    let claim_reg = PLIC.ctx(Context::from(my_hart())).claim();

    // Get the source
    let Some(source) = claim_reg.claim::<PlicSource>() else {
        // None if source_id = 0 (no interrupt pending...)
        // Maybe another hart claimed it first (if it's enabled on multiple harts)
        return;
    };
    let source_id = source.number();

    // Get the handler for this source
    let handler = HANDLERS.with(|handlers| handlers[source_id]);
    let Some(handler) = handler else {
        panic!("no handler for PLIC source {source_id}");
    };

    // Run the handler
    handler.on_interrupt();

    // Mark completion
    claim_reg.complete(source);
}
