use crate::{debug::debug, hart, locks::SpinLock};
use core::{hint::spin_loop, mem::MaybeUninit};
#[cfg(debug_assertions)]
use riscv::HartIdNumber;
use riscv::interrupt;

const MAX_NUM_THREADS: usize = 16;
const STACK_SIZE: usize = 4096;

#[repr(C)]
pub(crate) struct Context {
    pub(crate) ra: usize,
    pub(crate) sp: usize,
    pub(crate) s: [usize; 12],
}

impl Context {
    const EMPTY: Self = Self {
        ra: 0,
        sp: 0,
        s: [0; 12],
    };
}

#[repr(C, align(16))]
struct Stack {
    _bytes: [MaybeUninit<u8>; STACK_SIZE],
}

enum State {
    Free,
    Ready(fn()),
    Running(fn()),
}

struct Thread {
    state: State,
    context: Context,
    stack: Stack,
}

// Only access using the scheduler (lock)
static mut THREADS: [Thread; MAX_NUM_THREADS] = [const {
    Thread {
        state: State::Free,
        context: Context::EMPTY,
        stack: Stack {
            _bytes: [MaybeUninit::uninit(); STACK_SIZE],
        },
    }
}; MAX_NUM_THREADS];

// Index to start searching for the next thread to run (round robin)
static SCHEDULER: SpinLock<usize> = SpinLock::new(0);

pub(crate) struct HartThreads {
    idle: Context,
    current: Option<usize>,
    exiting: bool,
}

impl HartThreads {
    pub(crate) const fn new() -> Self {
        Self {
            idle: Context::EMPTY,
            current: None,
            exiting: false,
        }
    }
}

#[derive(Debug)]
pub(crate) struct NoThreadSlots;

// Run the given function in a new thread eventually
pub(crate) fn spawn(entrypoint: fn()) -> Result<(), NoThreadSlots> {
    let _scheduler = SCHEDULER.lock();

    // Raw pointer to the thread array so we don't borrow the whole thing
    // (other harts need to access the stacks of their own threads)
    let threads_ptr = (&raw mut THREADS).cast::<Thread>();

    for slot in 0..MAX_NUM_THREADS {
        unsafe {
            let thread = threads_ptr.add(slot);
            let State::Free = (*thread).state else {
                continue;
            };

            // We found a free slot

            // The entrypoint is always thread::start which calls the actual entrypoint
            // Cast function to void* to usize (avoids warning)
            let ra = start as *const () as usize;

            // Stack grows towards lower addresses
            // So jump from the top of the stack by a full stack size
            // This is now just past the end of the stack memory region
            let sp = (&raw mut (*thread).stack).add(1) as usize;

            (*thread).context = Context {
                ra,
                sp,
                ..Context::EMPTY
            };
            (*thread).state = State::Ready(entrypoint); // Actual entrypoint is saved here
        }

        return Ok(());
    }

    Err(NoThreadSlots)
}

// Idle thread, periodically schedules threads when available
pub(crate) unsafe fn idle() -> ! {
    debug!("Hart {}: Entering idle thread", hart::me().number());

    let local_ptr = hart::threads();

    interrupt::disable();

    loop {
        // This entire block is basically an IsrSpinLock (interrupts disabled + scheduler lock)
        // - Close the last thread (if we just returned from a thread)
        // - Run the "scheduler" to find the next thread to run
        let next = {
            let mut cursor = SCHEDULER.lock();

            unsafe {
                let local = &mut *local_ptr;

                // Did we just return from a thread?
                if let Some(slot) = local.current.take() {
                    let State::Running(entrypoint) = THREADS[slot].state else {
                        unreachable!("current thread is not running");
                    };
                    THREADS[slot].state = if local.exiting {
                        State::Free
                    } else {
                        State::Ready(entrypoint)
                    };
                    local.exiting = false;
                }

                // The "scheduler" picks the next thread
                for offset in 0..MAX_NUM_THREADS {
                    let slot = (*cursor + offset) % MAX_NUM_THREADS;
                    if let State::Ready(entrypoint) = THREADS[slot].state {
                        THREADS[slot].state = State::Running(entrypoint);
                        *cursor = (slot + 1) % MAX_NUM_THREADS;
                        local.current = Some(slot);
                        break;
                    }
                }

                // Return the next thread to run if we found one
                local.current
            }
        };

        // If we found a thread to run, switch to it
        // Otherwise, just spin for a bit and check again
        if let Some(slot) = next {
            debug!("Hart {}: Switching to thread {slot}", hart::me().number());

            unsafe {
                let from = &raw mut (*local_ptr).idle;
                let to = &raw const THREADS[slot].context;
                swtch(from, to);
            }

            debug!("Hart {}: Returned to idle thread", hart::me().number());
        } else {
            unsafe { interrupt::enable() }

            // In the future, use software interrupts and wfi
            for _ in 0..1024 {
                spin_loop();
            }

            interrupt::disable();
        }

        // At this point, we either just returned from a thread
        // or we didn't find a thread to run and just spun for a bit
    }
}

pub(crate) fn yield_now() {
    suspend(false);
    unsafe { interrupt::enable() }
}

fn suspend(exiting: bool) {
    interrupt::disable();

    let local = hart::threads();

    unsafe {
        let slot = (*local).current.expect("no running thread");
        (*local).exiting = exiting;

        // Always switch to the idle thread (which will schedule the next thread)
        let from = &raw mut THREADS[slot].context;
        let to = &raw const (*local).idle;
        swtch(from, to);
    }
}

// Entrypoint for all threads
extern "C" fn start() -> ! {
    // We are already set as the current thread on this hart
    // Use this to get the actual entrypoint from the thread record
    let slot = unsafe { (*hart::threads()).current }.expect("no running thread");

    let entrypoint = {
        let _scheduler = SCHEDULER.lock();

        unsafe {
            let State::Running(entrypoint) = THREADS[slot].state else {
                unreachable!("current thread is not running");
            };
            entrypoint
        }
    };

    // Enable interrupts (they were disabled when we switched to this thread)
    unsafe { interrupt::enable() }

    // Run the thread
    entrypoint();

    // Thread has exited, so call thread::suspend
    // to switch to the idle thread and clean up the thread record
    suspend(true);

    unreachable!("exited thread resumed");
}

unsafe extern "C" {
    // Both contexts belong to this hart at the switch, with SIE=0
    unsafe fn swtch(old: *mut Context, new: *const Context);
}
