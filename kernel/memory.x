ENTRY(_start)

/* 8 MiB of RAM */
MEMORY {
    RAM : ORIGIN = 0x80000000, LENGTH = 8M
}

REGION_ALIAS("REGION_TEXT", RAM);
REGION_ALIAS("REGION_RODATA", RAM);
REGION_ALIAS("REGION_DATA", RAM);
REGION_ALIAS("REGION_BSS", RAM);
REGION_ALIAS("REGION_HEAP", RAM);
REGION_ALIAS("REGION_STACK", RAM);

/* Tell link.x the hart and stack properties */
_max_hart_id = 3;
_hart_stack_size = 4K;
_stack_start = ALIGN(ADDR(.stack), 16) + (_max_hart_id + 1) * _hart_stack_size;

/* Align .rodata and .data with page size */
SECTIONS {
    .align_rodata : ALIGN(4K) { . = .; } > RAM
}
INSERT BEFORE .rodata;

SECTIONS {
    .align_data : ALIGN(4K) { . = .; } > RAM
}
INSERT BEFORE .data;

/* Assertions */
ASSERT(_start == ORIGIN(RAM), "QEMU boot code must start at RAM base")
ASSERT(ADDR(.rodata) % 4K == 0, ".rodata must be page-aligned")
ASSERT(ADDR(.data) % 4K == 0, ".data must be page-aligned")
