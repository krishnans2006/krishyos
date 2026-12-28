use crate::locks::IsrSpinLock;
use riscv::interrupt::Interrupt;
use riscv_rt::core_interrupt;

// QEMU's "virt" machine has sources 0-95 (0 is reserved)
const PLIC_MAX_SOURCE: usize = 95;

pub(crate) trait InterruptHandler: Sync {
    fn on_interrupt(&self);
}

type Handler = &'static dyn InterruptHandler;
type Handlers = IsrSpinLock<[Option<Handler>; PLIC_MAX_SOURCE + 1]>;

#[allow(dead_code)]
static HANDLERS: Handlers = IsrSpinLock::new([None; PLIC_MAX_SOURCE + 1]);

#[allow(dead_code)]
pub(crate) fn register_handler(source_id: usize, handler: Handler, _hart: usize) {
    assert!(
        (1..=PLIC_MAX_SOURCE).contains(&source_id),
        "invalid PLIC source ID"
    );

    HANDLERS.with(|handlers| {
        let slot = &mut handlers[source_id];

        assert!(
            slot.is_none(),
            "handler for PLIC source {source_id} already registered"
        );

        *slot = Some(handler);

        // TODO: Set PLIC registers to enable source for hart
    })
}

#[core_interrupt(Interrupt::SupervisorExternal)]
fn external_interrupt_handler() {
    // TODO: Claim from PLIC (riscv_peripheral)
    // Maybe there's a custom type for a PLIC source id?
    let source_id: usize = 5;

    let handler = HANDLERS.with(|handlers| handlers.get(source_id).copied().flatten());

    assert!(handler.is_some(), "no handler for PLIC source {source_id}");

    handler.unwrap().on_interrupt();

    // TODO: Mark the interrupt complete
}
