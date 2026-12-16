/* Isolated Linux test process, never packaged as an Anomalous vessel. */
OUTPUT_FORMAT(elf64-x86-64)
OUTPUT_ARCH(i386:x86-64)
ENTRY(probe_start)
PHDRS {
    image PT_LOAD FLAGS(5);
    arena PT_LOAD FLAGS(6);
    stack PT_LOAD FLAGS(6);
    host_stack PT_GNU_STACK FLAGS(6);
}
SECTIONS {
    . = 0x400000;
    .text : { KEEP(*(.text.probe_start)) *(.text .text.*) } :image
    .rodata : ALIGN(16) { *(.rodata .rodata.*) *(.data.rel.ro .data.rel.ro.*) } :image
    .forbidden (NOLOAD) : {
        *(.bss .bss.* COMMON) *(.data .data.*) *(.tdata .tdata.*) *(.tbss .tbss.*)
        *(.got .got.*) *(.plt .plt.*)
    }
    . = 0xa04000;
    .arena (NOLOAD) : { probe_arena = .; . += 320 * 4096; } :arena
    . += 4096;
    .stack (NOLOAD) : {
        probe_stack = .;
        . += 256 * 4096;
        probe_stack_top = .;
    } :stack
    /DISCARD/ : { *(.comment) *(.eh_frame*) *(.note*) }
}
ASSERT(SIZEOF(.forbidden) == 0, "probe must keep all writable state inside the arena and stack")
ASSERT(probe_start == 0x400000, "probe entry moved")
