# Only the reviewed GetKey x64 program can enter here. Its peer task has
# its own stack, mailbox and address space. The PE exits through an import.
.section .text.ny_vessel_rite,"ax",@progbits
.p2align 4
.global anomalous_ny_vessel_serial_peer_entry
.type anomalous_ny_vessel_serial_peer_entry, @function
anomalous_ny_vessel_serial_peer_entry:
    cld
    # The kernel enters on the upper boundary of one guarded stack page.
    testq $4095, %rsp
    jnz .Lvessel_invalid
    movq %rsp, getkey_stack_top(%rip)
    subq $32, %rsp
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

# Synchronous one-byte I/O. Carry the requested direction in EAX while
# validating the common arguments. Check the full HANDLE on each path.
getkey_read_file:
    xorl %eax, %eax
    jmp .Lcheck_io
getkey_write_file:
    movl $1, %eax
.Lcheck_io:
    # Keep 256 bytes below RSP for the native call chain. Above the return
    # address, four Win64 home slots and the fifth argument belong to this
    # call. Only the caller's live bytes at [RSP+48, stack_top) are offered.
    movq getkey_stack_top(%rip), %r11
    movq %r11, %r10
    subq %rsp, %r10
    cmpq $(4096 - 256), %r10
    ja .Lio_failed
    leaq -4(%r11), %r10
    cmpq %r10, %r9
    ja .Lio_failed
    leaq 8(%rsp), %r10
    testb $15, %r10b
    jnz .Lio_failed
    addq $40, %r10
    cmpq %r10, %r9
    jb .Lio_failed
    # Clear the whole validated DWORD before any other parameter failure.
    movl $0, (%r9)
    cmpl $1, %r8d
    jne .Lio_failed
    cmpq $0, 40(%rsp)
    jne .Lio_failed
    # Reject an overlapping byte without adding to an unchecked pointer.
    movq %rdx, %r8
    subq %r9, %r8
    cmpq $4, %r8
    jb .Lio_failed
    movq %r9, 8(%rsp)
    testl %eax, %eax
    jnz .Lwrite_source

    movabsq $getkey_stdin, %rax
    cmpq %rax, %rcx
    jne .Lio_failed
    cmpq %r10, %rdx
    jb .Lio_failed
    cmpq %r11, %rdx
    jae .Lio_failed
    cmpb $1, getkey_raw(%rip)
    jne .Lio_failed
    movb $0, getkey_raw(%rip)
    # Save the caller's actual buffer. The count pointer lives in our
    # first home slot. Three pushes align each System V call site.
    pushq %rdi
    pushq %rsi
    pushq %rdx
    callq anomalous_rite_input_read
getkey_read_returned:
    popq %rdx
    popq %rsi
    popq %rdi
    cmpq $1, anomalous_ny_vessel_line_length(%rip)
    jne .Lio_failed
    movb (%rax), %al
    movb %al, (%rdx)
    jmp .Lio_done

.Lio_failed:
    xorl %eax, %eax
    retq

.Lwrite_source:
    movabsq $getkey_stdout, %rax
    cmpq %rax, %rcx
    jne .Lio_failed
    cmpq %r10, %rdx
    jb .Lcheck_rodata
    cmpq %r11, %rdx
    jb .Lwrite_byte
.Lcheck_rodata:
    # Only WriteFile can read the loaded .rdata tail. Exclude the five
    # bound import addresses and all adjacent native code and metadata.
    leaq getkey_imports + 40(%rip), %rax
    cmpq %rax, %rdx
    jb .Lio_failed
    leaq getkey_imports_end(%rip), %rax
    cmpq %rax, %rdx
    jae .Lio_failed
.Lwrite_byte:
    # The peer console accepts printable bytes only. Pass a terminated
    # private copy so the text rite never scans past the caller's byte.
    movzbl (%rdx), %eax
    cmpb $32, %al
    jb .Lio_failed
    cmpb $126, %al
    ja .Lio_failed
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
.Lio_done:
    movq 8(%rsp), %r9
    movl $1, (%r9)
    movl $1, %eax
    retq

getkey_exit_process:
    # Forward the application's actual DWORD. The terminal task_exit
    # rite consumes the continuation. No foreign unwind is required.
    movl %ecx, %eax
    movq %rax, anomalous_ny_vessel_status(%rip)
    movq getkey_stack_top(%rip), %rsp
    jmp .Lvessel_exit

.section .bss.ny_vessel_state,"aw",@nobits
.p2align 3
getkey_stack_top: .zero 8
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
