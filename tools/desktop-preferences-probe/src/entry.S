// Test-only SysV entry. Leave the original process stack before entering NIL.
// No pointer into the process arguments or environment is passed to Rust.
.section .text.probe_start,"ax"
.global probe_start
probe_start:
    cld
    mov r12, rsp
    lea rdi, [rip + probe_stack]
    mov ecx, 131072
    mov rax, 0xa5a5a5a5a5a5a5a5
    rep stosq
    lea rsp, [rip + probe_stack_top]
    lea rdi, [rip + probe_arena]
    call probe_run
    mov rsp, r12

    // Inspect completed calls only. Count through the first changed word
    // from the bottom and include that word in the high-water measurement.
    lea rdi, [rip + probe_stack]
    mov ecx, 131072
    mov rax, 0xa5a5a5a5a5a5a5a5
    repe scasq
    lea rsi, [rcx*8 + 8]
    lea rdi, [rip + probe_arena]
    call probe_finish
    ud2
