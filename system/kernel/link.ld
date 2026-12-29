ENTRY(_start)
PHDRS { text PT_LOAD FLAGS(5); rodata PT_LOAD FLAGS(4); data PT_LOAD FLAGS(6); }
SECTIONS {
  . = 0xffffffff80000000;
  .text   : { *(.text .text.*) } :text
  . = ALIGN(4K);
  .rodata : { *(.rodata .rodata.*) } :rodata
  .eh_frame : { *(.eh_frame*) } :rodata
  RODATA_END = .;
  . = ALIGN(4K);
  .got    : { *(.got .got.*) } :data
  .data   : { *(.data .data.*) } :data
  .bss    : { *(.bss .bss.*) *(COMMON) } :data
}
