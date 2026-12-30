// Here's a quick preamble of the different types of locks
// and when they should be used for different types of critical sections
//
// - Single thread only: No lock (duh)
// - Single thread + ISR: Disable interrupts
// - Cooperative multi-thread: Just don't yield
// - Cooperative multi-thread + IO: SleepLock
//     If we're waiting on IO, might as well yield and wait on a condition
// - Multi-hart: SpinLock
//     So another hart doesn't enter the same critical section
// - Multi-hart + ISR: IsrSpinLock
//     This disables interrupts, then acquires a spinlock, runs the critical
//     section, releases the spinlock, and finally re-enables interrupts
// - Multi-hart + IO: SleepLock + yield
// - Preemptive: SleepLock
//     If it has to survive a context switch, then it must be a SleepLock
//     no matter what type of context switch (preemptive or cooperative)
//     This is so that if the lock isn't available, the thread yields and
//     doesn't spin forever, and the thread with the lock can get back to
//     running, finish its critical section, and release the lock

use crate::thread::Condition;
use spin::mutex::SpinMutex;

pub(crate) struct SpinLock<T>(SpinMutex<T>);

impl<T> SpinLock<T> {
    pub(crate) const fn new(value: T) -> Self {
        Self(SpinMutex::new(value))
    }

    pub(crate) fn with<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let mut guard = self.0.lock();
        f(&mut guard)
    }

    pub(crate) fn try_with<R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        let mut guard = self.0.try_lock()?;
        Some(f(&mut guard))
    }
}

pub(crate) struct IsrSpinLock<T>(SpinLock<T>);

impl<T> IsrSpinLock<T> {
    pub(crate) const fn new(value: T) -> Self {
        Self(SpinLock::new(value))
    }

    pub(crate) fn with<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        riscv::interrupt::free(|| self.0.with(f))
    }

    #[expect(dead_code)]
    pub(crate) fn try_with<R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        riscv::interrupt::free(|| self.0.try_with(f))
    }
}

pub(crate) struct SleepLock {
    held: IsrSpinLock<bool>,
    available: Condition<bool>,
}

impl SleepLock {
    pub(crate) const fn new() -> Self {
        Self {
            held: IsrSpinLock::new(false),
            available: Condition::new(|held| !*held),
        }
    }

    // May yield until it gets the lock!
    pub(crate) fn with<R>(&self, f: impl FnOnce() -> R) -> R {
        self.available.with(&self.held, |held| *held = true);
        let _guard = SleepLockGuard(self);
        f()
    }
}

struct SleepLockGuard<'a>(&'a SleepLock);

impl Drop for SleepLockGuard<'_> {
    fn drop(&mut self) {
        self.0.held.with(|held| {
            *held = false;
            self.0.available.broadcast();
        });
    }
}
