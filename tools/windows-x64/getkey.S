# Only the reviewed GetKey x64 program can enter here. Its peer task has
# its own stack, mailbox and address space. The PE exits through an import.
.section .text.ny_vessel_rite,"ax",@progbits
.p2align 4
.global anomalous_ny_vessel_serial_peer_entry
.type anomalous_ny_vessel_serial_peer_entry, @function
anomalous_ny_vessel_serial_peer_entry:
    cld
    testq $15, %rsp
    jnz .Lvessel_invalid
    subq $32, %rsp
    movq %rsp, getkey_home(%rip)
    callq getkey_entry
    ud2
.size anomalous_ny_vessel_serial_peer_entry, . - anomalous_ny_vessel_serial_peer_entry

# Private tokens carry no kernel authority. The peer has its own channel.
.set getkey_stdin,  0x000000010000000a
.set getkey_stdout, 0x000000010000000b
getkey_get_std_handle:
    movabsq $getkey_stdin, %rax
    cmpl $-10, %ecx
    je .Lhandle_done
    incq %rax
    cmpl $-11, %ecx
    je .Lhandle_done
    movq $-1, %rax
.Lhandle_done:
    retq

# Only the byte-oriented, unprocessed input mode is supported. The native
# session delivers a single key without line buffering or automatic echo.
getkey_set_console_mode:
    movabsq $getkey_stdin, %r10
    cmpq %r10, %rcx
    jne .Lio_failed
    testl %edx, %edx
    jne .Lio_failed
    movb $1, getkey_raw(%rip)
    movl $1, %eax
    retq

# Both calls use the PE entry's first two home slots for data and count.
# Validate against the saved entry frame before touching caller storage.
# The fifth Win64 argument follows the return address and 32 home bytes.
.macro getkey_check_io token
    leaq 8(%rsp), %r10
    testq $15, %r10
    jnz .Lio_failed
    movq getkey_home(%rip), %r10
    addq $8, %r10
    cmpq %r10, %r9
    jne .Lio_failed
    movl $0, (%r9)
    subq $8, %r10
    cmpq %r10, %rdx
    jne .Lio_failed
    movabsq $\token, %r10
    cmpq %r10, %rcx
    jne .Lio_failed
    cmpl $1, %r8d
    jne .Lio_failed
    cmpq $0, 40(%rsp)
    jne .Lio_failed
.endm

getkey_read_file:
    getkey_check_io getkey_stdin
    cmpb $1, getkey_raw(%rip)
    jne .Lio_failed
    movb $0, getkey_raw(%rip)
    # Three saves preserve Win64 nonvolatiles and align the SysV call.
    pushq %rdi
    pushq %rsi
    pushq %r9
    callq anomalous_rite_input_read
getkey_read_returned:
    popq %r9
    popq %rsi
    popq %rdi
    cmpq $1, anomalous_ny_vessel_line_length(%rip)
    jne .Lio_failed
    movb (%rax), %al
    movb %al, -8(%r9)
    jmp .Lio_done

getkey_write_file:
    getkey_check_io getkey_stdout
    # WriteFile takes a byte count. Pass a private, terminated copy to
    # the text rite. Never scan the application's stack for a terminator.
    movzbl (%rdx), %eax
    pushq %rdi
    pushq %rsi
    pushq %rax
    movq %rsp, %rdi
    callq anomalous_rite_console_write
getkey_write_returned:
    addq $8, %rsp
    popq %rsi
    popq %rdi
    cmpq $1, %rax
    jne .Lio_failed
    movq getkey_home(%rip), %r9
    addq $8, %r9
.Lio_done:
    movl $1, (%r9)
    movl $1, %eax
    retq
.Lio_failed:
    xorl %eax, %eax
    retq

getkey_exit_process:
    # Forward the application's actual DWORD. The terminal task_exit
    # rite consumes the continuation. No foreign unwind is required.
    movl %ecx, %eax
    movq %rax, anomalous_ny_vessel_status(%rip)
    movq getkey_home(%rip), %rsp
    jmp .Lvessel_exit

.section .bss.ny_vessel_state,"aw",@nobits
.p2align 3
getkey_home: .zero 8
getkey_raw: .zero 1

# The linked template is inert. The supervisor populates both holes only
# in the peer's private frames, after accepting a plan from user space.
.section .getkey_code,"ax",@progbits
.global getkey_entry
getkey_entry:
.zero 154
getkey_code_end:
.section .getkey_imports,"a",@progbits
.global getkey_imports
getkey_imports:
.zero 230
getkey_imports_end:

# Trusted placement policy, independent of the guest's offer. The first
# seven addresses come from this link. The five bindings are sorted by
# import name. Each transfer names the file (0) or binding table (1),
# a byte offset in that source, an offset from getkey_entry, and a size.
.section .ny_peer_policy,"a",@progbits
.p2align 3
.global getkey_policy
getkey_policy:
.quad getkey_entry, getkey_imports
.quad getkey_exit_process, getkey_get_std_handle, getkey_read_file
.quad getkey_set_console_mode, getkey_write_file
.long 0, 1024,    0, 154
.long 1,   32, 4096,   8
.long 1,   16, 4104,   8
.long 1,   24, 4112,   8
.long 1,    8, 4120,   8
.long 1,    0, 4128,   8
.long 0, 1576, 4136, 190
getkey_policy_end:
