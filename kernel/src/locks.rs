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

use crate::{hart, thread::Condition};
use core::{
    cell::UnsafeCell,
    hint::spin_loop,
    sync::atomic::{AtomicU32, Ordering},
};
use riscv::HartIdNumber;

const UNLOCKED: u32 = 0;
const UNKNOWN_OWNER: u32 = u32::MAX;

fn current_owner() -> u32 {
    hart::try_me().map_or(UNKNOWN_OWNER, |hart| (hart.number() as u32) + 1)
}

pub(crate) struct SpinLock<T> {
    owner: AtomicU32,
    value: UnsafeCell<T>,
}

unsafe impl<T: Send> Sync for SpinLock<T> {}

impl<T> SpinLock<T> {
    pub(crate) const fn new(value: T) -> Self {
        Self {
            owner: AtomicU32::new(UNLOCKED),
            value: UnsafeCell::new(value),
        }
    }

    pub(crate) fn with<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let owner = current_owner();
        loop {
            if let Some(guard) = self.try_lock(owner) {
                return guard.with(f);
            }
            while self.owner.load(Ordering::Relaxed) != UNLOCKED {
                spin_loop();
            }
        }
    }

    pub(crate) fn try_with<R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        Some(self.try_lock(current_owner())?.with(f))
    }

    pub(crate) fn owner(&self) -> Option<hart::Hart> {
        // Get the owner hart
        // This is useful for panic, which permanently stalls the hart that panicked
        // so if we panicked while holding the lock, we can tell and bypass it
        match self.owner.load(Ordering::Relaxed) {
            UNLOCKED | UNKNOWN_OWNER => None,
            owner => hart::Hart::from_number((owner - 1) as usize).ok(),
        }
    }

    // Only use this if you know what you're doing!
    // Do not access the lock after calling this!
    pub(crate) unsafe fn force_unlock(&self) {
        // Use Ordering::Release so the next acquire gets all the writes from the .with()
        self.owner.store(UNLOCKED, Ordering::Release);
    }

    fn try_lock(&self, owner: u32) -> Option<SpinLockGuard<'_, T>> {
        // Using Ordering::Acquire here makes sure that we get the latest value of
        // self.value, since Ordering::Release was used when the lock was released
        self.owner
            .compare_exchange(UNLOCKED, owner, Ordering::Acquire, Ordering::Relaxed)
            .ok()?;
        Some(SpinLockGuard(self))
    }
}

struct SpinLockGuard<'a, T>(&'a SpinLock<T>);

impl<T> SpinLockGuard<'_, T> {
    fn with<R>(self, f: impl FnOnce(&mut T) -> R) -> R {
        // The guard exclusively owns the lock
        f(unsafe { &mut *self.0.value.get() })
    }
}

impl<T> Drop for SpinLockGuard<'_, T> {
    fn drop(&mut self) {
        unsafe { self.0.force_unlock() };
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

    pub(crate) fn owner(&self) -> Option<hart::Hart> {
        self.0.owner()
    }

    // Only use this if you know what you're doing!
    // Do not access the lock after calling this!
    pub(crate) unsafe fn force_unlock(&self) {
        unsafe { self.0.force_unlock() };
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
