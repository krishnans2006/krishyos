.pushsection .text._start, "ax", @progbits

.globl _start
.balign 4
_start:
_mmode_start:
    # Set initial stack pointer
    # This could be done in _smode_start, but seems better to set early
    lla     sp, __stack_top

    # Configure physical memory protection (PMP)

    # [0x00000000, 0x00000100) guard - none
    # [0x00000000, 0x80000000) MMIO  - read/write
    # [0x80000000, 0x88000000) RAM   - read/write/execute
    li      t0, (0>>2) | ((0x100>>3)-1)
    csrw    pmpaddr0, t0
    li      t0, (0>>2) | ((0x80000000>>3)-1)
    csrw    pmpaddr1, t0
    li      t0, (0x80000000>>2) | ((0x8000000>>3)-1)
    csrw    pmpaddr2, t0

    # pmpcfg2 = 1'00'11'111 (L,NAPOT,XWR)
    # pmpcfg1 = 1'00'11'011 (L,NAPOT,RW)
    # pmpcfg0 = 1'00'11'000 (L,NAPOT,na)
    li      t0, 0x9f9b98
    csrw    pmpcfg0, t0

    # Apply permissions (invalidate TLB)
    sfence.vma zero, zero

    # M-mode setup

    # Delegate interrupts/exceptions to S-mode
    li      t0, 0xb1ff  # everything but S-mode ecall (see.s)
    csrw    medeleg, t0
    li      t0, 0x222  # software, timer, external interrupts
    csrw    mideleg, t0

    # M-mode trap handler (see.s)
    lla     t0, _mmode_trap_entry
    csrw    mtvec, t0

    # Allow S-mode to read cycle, time, and instret
    csrs    mcounteren, 7

    # Switch to S-mode (MPP=01, SIE=0, MPIE=1)

    # MPP=01 sets S-mode, but this only applies on mret
    # S-mode interrupts will be enabled later, once stvec is set up
    # MPIE=1 sets MIE=1 on mret, so we get M-mode interrupts
    # (this is good, and we already set mtvec so it's safe)
    li      t0, 0x1002
    li      t1, 0x0880
    csrc    mstatus, t0
    csrs    mstatus, t1

    lla     t0, _smode_start
    csrw    mepc, t0  # Go to S-mode entry point on mret
    mret

_smode_start:
    # S-mode trap handler (trap.s)
    lla     t0, _smode_trap_entry
    csrw    stvec, t0

    # Allow U-mode to read cycle, time, and instret
    csrs    scounteren, 7

    # Initialize sscratch to 0
    csrw    sscratch, zero

    # Set fp, ra
    mv      fp, zero
    lla     ra, halt_success  # defined in see.s

    # Jump to Rust
    tail    {main}

.popsection
