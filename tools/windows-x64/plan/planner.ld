/* Position the planner in its own Ny task. Only the RX segment is copied
   from the file. The task starts with zeroed state and a fresh plan arena. */
OUTPUT_FORMAT(elf64-x86-64)
OUTPUT_ARCH(i386:x86-64)
ENTRY(planner_entry)
PHDRS {
    image PT_LOAD FLAGS(5);
    state PT_LOAD FLAGS(6);
}
SECTIONS {
    . = 0x600000001000;
    .text : {
        KEEP(*(.text.planner_entry))
        *(.text .text.* .ltext .ltext.*)
    } :image
    .rodata : { *(.rodata .rodata.* .lrodata .lrodata.*) } :image
    planner_end = .;
    . = 0x600000003000;
    .bss (NOLOAD) : { *(.bss .bss.* .lbss .lbss.* COMMON) } :state
    .forbidden (NOLOAD) : {
        *(.data .data.* .ldata .ldata.* .tdata .tdata.* .tbss .tbss.*)
        *(.got .got.* .plt .plt.* .iplt .igot.* .rela .rela.* .rel .rel.*)
    }
    /DISCARD/ : { *(.eh_frame .eh_frame.* .comment .note.GNU-stack .note.gnu.property) }
}
ASSERT(planner_entry == 0x600000001000, "planner entry moved")
ASSERT(planner_end <= 0x600000003000, "planner exceeds two RX pages")
ASSERT(SIZEOF(.bss) <= 0x1000, "planner state exceeds one page")
ASSERT(SIZEOF(.forbidden) == 0, "unsupported planner section")
