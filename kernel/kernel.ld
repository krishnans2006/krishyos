ENTRY(_start)

SECTIONS {
    . = 0x80000000;

    .text : {
        *(.text._start)
        *(.text .text.*)
    }

    . = ALIGN(4096);

    .rodata : {
        *(.srodata .srodata.*)
        *(.rodata .rodata.*)
    }

    . = ALIGN(4096);

    .data : {
        *(.sdata .sdata.*)
        *(.data .data.*)
    }

    .bss (NOLOAD) : {
        *(.sbss .sbss.*)
        *(.bss .bss.*)

        . = ALIGN(16);
        . += 4096;
        __stack_top = .;
    }

    ASSERT(_start == 0x80000000, "QEMU boot code must start at RAM base")
}
