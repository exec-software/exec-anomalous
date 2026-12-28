/* The native task has a private RX image, one cleared state page and one
   cleared heap page. The Mach-O task has no access to any of these pages. */
OUTPUT_FORMAT(elf64-x86-64)
OUTPUT_ARCH(i386:x86-64)
ENTRY(darwin_veil_start)
PHDRS {
    image PT_LOAD FLAGS(5);
    state PT_LOAD FLAGS(6);
}
SECTIONS {
    . = 0x400000;
    .text : ALIGN(16) {
        KEEP(*(.text.darwin_entry))
        *(.text .text.* .ltext .ltext.*)
    } :image
    .rodata : ALIGN(16) { *(.rodata .rodata.* .lrodata .lrodata.*) } :image
    darwin_veil_end = .;
    . = 0x800000;
    .bss (NOLOAD) : ALIGN(16) { *(.bss .bss.* .lbss .lbss.* COMMON) } :state
    . = 0x801000;
    .arena (NOLOAD) : { . += 0x1000; } :state
    .forbidden (NOLOAD) : {
        *(.data .data.* .ldata .ldata.* .tdata .tdata.* .tbss .tbss.*)
        *(.got .got.* .plt .plt.* .iplt .igot.*)
        *(.init .fini .init_array .init_array.* .fini_array .fini_array.*)
        *(.preinit_array .preinit_array.* .ctors .dtors)
        *(.interp .dynamic .dynsym .dynstr .hash .gnu.hash)
        *(.rela .rela.* .rel .rel.*)
    }
    /DISCARD/ : { *(.comment .eh_frame .eh_frame.* .eh_frame_hdr .note.GNU-stack .note.gnu.property) }
}
ASSERT(darwin_veil_start == 0x400000, "Darwin veil entry moved")
ASSERT(darwin_veil_end <= 0x402000, "Darwin veil RX exceeds two pages")
ASSERT(SIZEOF(.bss) <= 0x1000, "Darwin veil state overlaps its heap")
ASSERT(SIZEOF(.forbidden) == 0, "Darwin veil has unsupported sections")
