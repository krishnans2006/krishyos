    .pushsection .text._start, "ax", @progbits
    .balign 4
    .globl _start
_start:
    lla sp, __stack_top
    tail {main}
    .popsection
