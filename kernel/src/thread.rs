use crate::{debug::debug, hart, locks::IsrSpinLock};
use core::mem::MaybeUninit;
#[cfg(debug_assertions)]
use riscv::HartIdNumber;
use riscv::{
    asm, interrupt,
    register::{sie, sip, sstatus},
};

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
    Parking { entrypoint: fn(), notified: bool }, // Waiting on a condition (before handoff to idle)
    Waiting(fn()),                                // Waiting on a condition (after handoff to idle)
}

struct Thread {
    state: State,
    context: Context,
    stack: Stack,
}

// Only access using the scheduler (lock)
// A running thread's stack and context is "owned" by the hart it's running on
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
// The lock also needs to be held for any operation that modifies THREADS
// (interrupt handlers take this lock to wake condition waiters)
pub(crate) static SCHEDULER: IsrSpinLock<usize> = IsrSpinLock::new(0);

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
    SCHEDULER.with(|_| {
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
    })?;

    // We added a thread, so wake up any idle harts
    hart::wake_peers();
    Ok(())
}

// Idle thread, schedules threads when available
pub(crate) unsafe fn idle() -> ! {
    debug!("Hart {}: Entering idle thread", hart::me().number());

    let local_ptr = hart::threads();

    interrupt::disable();

    loop {
        let next = SCHEDULER.with(|cursor| unsafe {
            let local = &mut *local_ptr;

            // Did we just return from a thread?
            if let Some(slot) = local.current.take() {
                THREADS[slot].state = match THREADS[slot].state {
                    // The last thread is either:
                    // - Yielding (Running -> Ready)
                    // - Exiting (Running -> Free)
                    // - Parking
                    //   - If the condition broadcasted between the thread yielding
                    //     and now, then the thread is ready (Parking -> Ready)
                    //   - If the condition hasn't been broadcasted yet, then
                    //     the thread is still waiting (Parking -> Waiting)
                    State::Running(entrypoint) => {
                        if local.exiting {
                            State::Free
                        } else {
                            State::Ready(entrypoint)
                        }
                    }
                    State::Parking {
                        entrypoint,
                        notified,
                    } => {
                        if notified {
                            State::Ready(entrypoint)
                        } else {
                            State::Waiting(entrypoint)
                        }
                    }
                    _ => unreachable!("outgoing thread is not running or parking"),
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
        });

        // If we found a thread to run, switch to it
        // Otherwise, wait for a supervisor software interrupt from another hart
        if let Some(slot) = next {
            debug!("Hart {}: Switching to thread {slot}", hart::me().number());

            unsafe {
                let from = &raw mut (*local_ptr).idle;
                let to = &raw const THREADS[slot].context;
                swtch(from, to);
            }

            debug!("Hart {}: Returned to idle thread", hart::me().number());
        } else {
            // Enable sie.SSIE so we get woken up from wfi
            // Note that global interrupts (sstatus.SIE) are still disabled
            // that's okay and ideal - we don't want to handle it as a trap
            unsafe { sie::set_ssoft() }

            asm::wfi();

            unsafe {
                // We're no longer idle so disable sie.SSIE again
                sie::clear_ssoft();
                // And clear the pending software interrupt since we're handling it now
                sip::clear_ssoft();
            }

            // Quickly enable interrupts so we can handle them if needed
            // For example, if we got woken up because of a timer interrupt (or other)
            // instead of a software interrupt, we want to handle it through the trap handler
            // In these cases we will get back here in the next loop iteration
            // since there will still be no threads to run
            unsafe { interrupt::enable() }
            interrupt::disable();
        }

        // At this point, we either just returned from a thread
        // or we didn't find a thread to run, idled, and got woken up
    }
}

pub(crate) fn yield_now() {
    // If you want to yield_now while holding a lock, use a SleepLock/Condition
    // instead of an IsrSpinLock
    assert!(
        sstatus::read().sie(),
        "yield_now requires interrupts to be enabled"
    );

    suspend(false);

    // When we get here, interrupts got disabled, so re-enable them
    unsafe { interrupt::enable() }

    // Return to the caller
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

    let entrypoint = SCHEDULER.with(|_| unsafe {
        let State::Running(entrypoint) = THREADS[slot].state else {
            unreachable!("current thread is not running");
        };
        entrypoint
    });

    // Enable interrupts (they were disabled when we switched to this thread)
    unsafe { interrupt::enable() }

    // Run the thread
    entrypoint();

    // Thread has exited, so call thread::suspend
    // to switch to the idle thread and clean up the thread record
    suspend(true);

    unreachable!("exited thread resumed");
}

// A condition over a variable (T)
// Normally, there's an IsrSpinLock<T> protecting the variable, which
// we acquire while checking the condition (passed in as `state`)
pub(crate) struct Condition<T> {
    is_ready: fn(&T) -> bool,
    waiters: IsrSpinLock<[bool; MAX_NUM_THREADS]>,
}

impl<T> Condition<T> {
    // Create a condition over a variable and specify when the condition is satisfied
    pub(crate) const fn new(is_ready: fn(&T) -> bool) -> Self {
        Self {
            is_ready,
            waiters: IsrSpinLock::new([false; MAX_NUM_THREADS]),
        }
    }

    // Run f() under state.with() once the condition is satisfied
    // Call with interrupts enabled and no spinlocks held
    // This may yield to a different thread!
    pub(crate) fn with<R>(&self, state: &IsrSpinLock<T>, f: impl FnOnce(&mut T) -> R) -> R {
        // Use an option with .take() to ensure f() is only called once
        let mut f = Some(f);

        loop {
            // Attempt to run f()
            let result = state.with(|state| {
                // Check if the condition is satisfied
                if (self.is_ready)(state) {
                    // It is, so run the closure and return the result
                    let f = f.take().expect("condition closure already called");
                    return Some(f(state));
                }

                // Condition isn't satisfied, so park this thread and yield to another thread
                let slot = unsafe { (*hart::threads()).current }.expect("no running thread");

                // Lock order is data, waiters, scheduler
                // Always use this order to prevent deadlock
                self.waiters.with(|waiters| {
                    SCHEDULER.with(|_| unsafe {
                        let State::Running(entrypoint) = THREADS[slot].state else {
                            unreachable!("waiting thread is not running");
                        };

                        waiters[slot] = true;
                        THREADS[slot].state = State::Parking {
                            entrypoint,
                            notified: false,
                        };
                    });
                });
                None
            });

            // All locks are released at this point

            // We ran f() successfully, return the result
            if let Some(result) = result {
                return result;
            }

            // Condition wasn't satisfied, and we are now parked
            // Yield to another thread and wait to be woken up
            // The idle thread finishes the job and moves us to State::Waiting
            yield_now();
        }
    }

    pub(crate) fn broadcast(&self) {
        let became_ready = self.waiters.with(|waiters| {
            // Nobody is waiting for this condition
            if !waiters.contains(&true) {
                return false;
            }

            SCHEDULER.with(|_| unsafe {
                let mut became_ready = false;
                for (slot, waiting) in waiters.iter_mut().enumerate() {
                    if !*waiting {
                        continue;
                    }

                    THREADS[slot].state = match THREADS[slot].state {
                        // The thread we need to wake up hasn't finished parking yet
                        // In other words, we got the scheduler lock after the thread parked itself
                        // but before the idle thread got the lock to move it to State::Waiting
                        // So, mark it as notified (idle thread reads this and marks it ready)
                        State::Parking { entrypoint, .. } => State::Parking {
                            entrypoint,
                            notified: true,
                        },
                        State::Waiting(entrypoint) => {
                            became_ready = true;
                            State::Ready(entrypoint)
                        }
                        _ => unreachable!("condition waiter is not parking or waiting"),
                    };

                    // We woke up the thread so it's no longer waiting
                    *waiting = false;
                }
                became_ready
            })
        });

        if became_ready {
            hart::wake_peers();
        }
    }
}

unsafe extern "C" {
    // Both contexts belong to this hart at the switch, with SIE=0
    unsafe fn swtch(old: *mut Context, new: *const Context);
}
