.equ    CLINT_MSIP_BASE, 0x02000000

.pushsection .init.mp_hook, "ax", @progbits

.globl _mp_hook
.type _mp_hook, @function
.balign 4
_mp_hook:
    # https://docs.rs/riscv-rt/0.18.0/riscv_rt/#_mp_hook-for-multi-core-targets-only
    # We already have a stack

    # M-mode trap handler (see.s)
    # Set this up first since non-boot harts use software interrupts
    lla     t0, _mmode_trap_entry
    csrw    mtvec, t0

    # Skip the waiting stage if we are the boot hart (hart 0)
    beqz    a0, hart_init

# If we get here, we are a non-boot hart
# We need to wait for the boot hart to send us a software interrupt to continue
non_boot_hart:
    # Set mie.MSIE to enable software interrupts
    # Note that mstatus.MIE is still disabled, but apparently that's okay
    # and just this is enough to get us to skip the `wfi` below when ready
    csrsi   mie, 8

1:  wfi
    csrr    t0, mip    # Check the pending interrupt
    andi    t0, t0, 8  # Is it a software interrupt?
    beqz    t0, 1b     # No? Then go back to waiting

    # We have been awoken
    # "Handle" the software interrupt by clearing it
    # And disable software interrupts so we're back to scratch
    csrci   mie, 8
    li      t0, CLINT_MSIP_BASE
    slli    t1, a0, 2
    add     t0, t0, t1  # This is our hart's MSIP register (BASE + 4*hart_id)
    sw      zero, (t0)

# All harts eventually get here and run this to initialize themselves
# The boot hart sends the software interrupt to the non-boot harts in main.rs,
# after it initializes itself (below) and then the RAM (riscv-rt handles this)
# So that isn't anywhere in this file
hart_init:
    # First, set the return value of _mp_hook to what's required
    # 1 if we are the boot hart, 0 otherwise
    # This tells riscv-rt which hart will initialize the RAM
    seqz    a0, a0

    # Configure physical memory protection (PMP)

    # [0x00000000, 0x00000100) guard - none
    # [0x00000000, 0x80000000) MMIO  - read/write
    # [0x80000000, 0x80800000) RAM   - read/write/execute
    li      t0, (0>>2) | ((0x100>>3)-1)
    csrw    pmpaddr0, t0
    li      t0, (0>>2) | ((0x80000000>>3)-1)
    csrw    pmpaddr1, t0
    li      t0, (0x80000000>>2) | ((0x00800000>>3)-1)
    csrw    pmpaddr2, t0

    # pmpcfg0 2 = 1'00'11'111 (L,NAPOT,XWR)
    # pmpcfg0 1 = 1'00'11'011 (L,NAPOT,RW)
    # pmpcfg0 0 = 1'00'11'000 (L,NAPOT,na)
    li      t0, 0x9f9b98
    csrw    pmpcfg0, t0

    # Fun fact: RISC-V spec doesn't force satp to default to zero
    # So we have to do it ourselves here yay
    csrw    satp, zero

    # Invalidate TLB (required after PMP or satp changes)
    sfence.vma zero, zero

    # M-mode setup

    # Delegate interrupts/exceptions to S-mode
    li      t0, 0xb1ff  # everything but S-mode ecall (see.s)
    csrw    medeleg, t0
    li      t0, 0x222  # software, timer, external interrupts
    csrw    mideleg, t0

    # Allow S-mode to read cycle, time, and instret
    csrs    mcounteren, 7

    # Allow U-mode to read cycle, time, and instret
    csrs    scounteren, 7

    # Initialize sscratch to 0
    csrw    sscratch, zero

    # Return to the runtime in S-mode (MPP=01, SIE=0, MPIE=1)
    # MPP=01 sets S-mode, but this only applies on mret
    # S-mode interrupts will be enabled later, once stvec is set up
    # MPIE=1 sets MIE=1 on mret, so we get M-mode interrupts
    # (this is good, and we already set mtvec so it's safe)
    li      t0, 0x1002
    li      t1, 0x0880
    csrc    mstatus, t0
    csrs    mstatus, t1
    csrw    mepc, ra
    mret

.size _mp_hook, . - _mp_hook

.popsection
