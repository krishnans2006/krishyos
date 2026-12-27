# KrishyOS

WIP

```sh
nix develop
cd kernel
cargo run
```

## Notes

### Startup hooks in riscv-rt

Just for reference.

- `_mp_hook`: Runs on every hart before RAM initialiation, picks the boot hart
- `__pre_init`: Runs only on the boot hart before RAM initialization
- `__post_init`: Runs only on the boot hart after RAM initialization
- `#[entry]`: Runs on all harts after RAM and trap initialization

### U-mode traps

Current setup won't easily extend to handle U-mode traps, particularly the part where we switch to the kernel stack (saved in `sscratch` while in U-mode). To accomplish this, we can either override `_start_trap`, or use something like `_pre_init_trap` or `pre-default-start-trap` (TODO research on which is optimal). It could look something like this:

```asm
csrrw sp, sscratch, sp
bnez sp, umode_trap_handler
csrrw sp, sscratch, zero
j smode_trap_handler
```

In this case, `umode_trap_handler` would read the user's `sp` from `sscratch`, save it, handle the trap, then run preemption to switch to a different user thread, putting that thread's `sp` into `sscratch` before returning to U-mode. This should work for preemption. `smode_trap_handler` should just work as normal, with no preemption.

## Credits

- [Slides from UIUC's ECE 391 (Fall 2025)](https://courses.grainger.illinois.edu/ece391/fa2025/)
- [Slides from UIUC's ECE 498 OS (Fall 2026)](https://courses.grainger.illinois.edu/ece498os/fa2026/)
- [Philipp Oppermann - Writing an OS in Rust](https://os.phil-opp.com/)
- [Mara Bos - Rust Atomics and Locks](https://mara.nl/atomics/)
