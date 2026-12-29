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

Current setup won't easily extend to handle U-mode traps, particularly the part where we switch to the kernel stack (saved in `HartState.kernel_sp` while in U-mode). To accomplish this, we can either override `_start_trap`, or use something like `_pre_init_trap` or `pre-default-start-trap` (TODO research on which is optimal).

Since `sscratch` points to the current `HartState` record, we can check `sstatus.SPP` to choose between `umode_trap_handler` and `smode_trap_handler`.

In this case, `umode_trap_handler` would save the user's `sp`, load the kernel stack pointer from `HartState.kernel_sp` and clear the field, then handle the trap and allow preemption. Before returning to U-mode, it would put the resumed thread's kernel stack pointer in `HartState.kernel_sp`. `smode_trap_handler` should just work as normal, with no preemption.

## Credits

- [Slides from UIUC's ECE 391 (Fall 2025)](https://courses.grainger.illinois.edu/ece391/fa2025/)
- [Slides from UIUC's ECE 498 OS (Fall 2026)](https://courses.grainger.illinois.edu/ece498os/fa2026/)
- [Philipp Oppermann - Writing an OS in Rust](https://os.phil-opp.com/)
- [Mara Bos - Rust Atomics and Locks](https://mara.nl/atomics/)
