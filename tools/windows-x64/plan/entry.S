# SysV bindings for a separate, integer-only Ny task. The input is a copy
# in private RW, non-executable pages. The supervisor compares it with
# its private receive buffer after exit. Output is seven 16-byte records.
# The filter reserves one extra writable page before the mailbox.
# The input starts on the next page. Three input pages and a guard
# separate it from the task's single stack page.
.set file_base, mailbox + 0x1000
.set file_bytes, 9864
.set plan_base, 0x600000004000
.set stack_top, file_base + 0x5000
.set exit_trace, 0x4e59564553534c32

.section .text.planner_entry,"ax",@progbits
.global planner_entry
.type planner_entry, @function
planner_entry:
    cld
    testq $15, %rsp
    jnz .Linvalid
    callq __ny_entry
    jmp planner_submit
.size planner_entry, . - planner_entry

# The pinned freestanding runtime has a weak failure callback. Turn a
# runtime failure into a failed plan, even if it interrupted a host call.
.global __ny_host_fail
.type __ny_host_fail, @function
__ny_host_fail:
    movabsq $stack_top, %rsp
    movl $70, %eax
    jmp planner_submit
.size __ny_host_fail, . - __ny_host_fail

.global planner_submit
.type planner_submit, @function
planner_submit:
    # The only permitted rite is task_exit, with an eight-byte status.
    movabsq $mailbox, %r15
    movl %eax, 40(%r15)
    movl $0, 44(%r15)
    movw $40, 0(%r15)
    movw $3, 2(%r15)
    movw $4, 4(%r15)
    movw $0, 6(%r15)
    movq $4, 8(%r15)
    movl $8, 16(%r15)
    movl $8, 20(%r15)
    movabsq $exit_trace, %rax
    movq %rax, 24(%r15)
    movq %rax, 32(%r15)
    xorl %eax, %eax
    xorl %ebx, %ebx
    xorl %ecx, %ecx
    xorl %edx, %edx
    xorl %ebp, %ebp
    xorl %esi, %esi
    xorl %edi, %edi
    xorl %r8d, %r8d
    xorl %r9d, %r9d
    xorl %r10d, %r10d
    xorl %r11d, %r11d
    xorl %r12d, %r12d
    xorl %r13d, %r13d
    xorl %r14d, %r14d
    pushq $2
    popfq
    int $0xf3
.global planner_exit_return
planner_exit_return:
.Linvalid:
    ud2
.size planner_submit, . - planner_submit

# Zero-extend a DWORD. The unsigned comparison also rejects negative
# offsets. No read can reach padding in the file mapping's final page.
.global planner_dword
.type planner_dword, @function
planner_dword:
    cmpq $file_bytes-4, %rdi
    ja .Lbad_offset
    movabsq $file_base, %rax
    movl (%rax,%rdi), %eax
    retq
.Lbad_offset:
    movq $-1, %rax
    retq
.size planner_dword, . - planner_dword

# Compare a file string with a Ny literal, including its NUL. The
# exclusive bound is the end of the name area chosen by the Ny reader.
.global planner_equal
.type planner_equal, @function
planner_equal:
    xorl %eax, %eax
    cmpq $file_bytes, %rsi
    ja .Ldone
    movabsq $file_base, %r8
.Lcompare:
    cmpq %rsi, %rdi
    jae .Ldone
    movb (%r8,%rdi), %cl
    cmpb (%rdx), %cl
    jne .Ldone
    incq %rdi
    incq %rdx
    testb %cl, %cl
    jnz .Lcompare
    incl %eax
.Ldone:
    retq
.size planner_equal, . - planner_equal

# Write only into the plan arena. No element is interpreted as a pointer.
.global planner_span
.type planner_span, @function
planner_span:
    xorl %eax, %eax
    cmpq $7, %rdi
    jae .Lspan_done
    shlq $4, %rdi
    movabsq $plan_base, %r9
    movl %esi, 0(%r9,%rdi)
    movl %edx, 4(%r9,%rdi)
    movl %ecx, 8(%r9,%rdi)
    movl %r8d, 12(%r9,%rdi)
    incl %eax
.Lspan_done:
    retq
.size planner_span, . - planner_span
.section .note.GNU-stack,"",@progbits
