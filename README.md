# KrishyOS

WIP

```sh
nix develop
cd kernel
cargo run
```

## Notes

Current setup won't easily extend to handle U-mode traps, particularly the part where we switch to the kernel stack (saved in `sscratch` while in U-mode). To accomplish this, we can either override `_start_trap`, or use something like `_pre_init_trap` or `pre-default-start-trap` (TODO research on which is optimal). It could look something like this:

```asm
csrrw sp, sscratch, sp
bnez sp, umode_trap_handler
csrrw sp, sscratch, zero
j smode_trap_handler
```

In this case, `umode_trap_handler` would read the user's `sp` from `sscratch`, save it, handle the trap, then run preemption to switch to a different user thread, putting that thread's `sp` into `sscratch` before returning to U-mode. This should work for preemption. `smode_trap_handler` should just work as normal, with no preemption.
