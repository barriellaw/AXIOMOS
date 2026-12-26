OUTPUT_FORMAT(binary)
SECTIONS { . = 0x100; .com : { KEEP(*(.com)) } /DISCARD/ : { *(.text*) *(.rodata*) *(.data*) *(.eh_frame*) *(.comment*) *(.note*) } }
