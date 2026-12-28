# The pinned x64 filter receives one bounded chunk and then EOF. Its
# instructions do the transformation in their own zero-filled .data.
.section .text.ny_vessel_rite,"ax",@progbits
.p2align 4
.set rot13_stack_top, 0x0000600000009000
.set rot13_stdin,  0x000000010000000a
.set rot13_stdout, 0x000000010000000b
.set rot13_capacity, 8192
.set rot13_limit, 16
.global anomalous_ny_vessel_serial_peer_entry
.type anomalous_ny_vessel_serial_peer_entry, @function
anomalous_ny_vessel_serial_peer_entry:
    cld
    movabsq $rot13_stack_top, %rax
    cmpq %rax, %rsp
    jne .Lvessel_invalid
    subq $32, %rsp
    callq rot13_entry
    ud2
.size anomalous_ny_vessel_serial_peer_entry, . - anomalous_ny_vessel_serial_peer_entry

rot13_get_std_handle:
    movabsq $rot13_stdin, %rax
    cmpl $-10, %ecx
    je .Lhandle_done
    incq %rax
    cmpl $-11, %ecx
    je .Lhandle_done
    movq $-1, %rax
.Lhandle_done:
    retq

# Only Sleep(0) is admitted. The native task is parked for the duration
# of this call, so there is no other runnable user task to yield to.
rot13_sleep:
    testl %ecx, %ecx
    jnz .Lvessel_invalid
    retq

rot13_read_file:
    xorl %eax, %eax
    jmp .Lcheck_io
rot13_write_file:
    movl $1, %eax
.Lcheck_io:
    # Leave 256 bytes for native saves and calls in the guarded stack
    # page. Exclude our return address, home area and fifth argument.
    movabsq $rot13_stack_top, %r11
    movq %r11, %r10
    subq %rsp, %r10
    cmpq $(4096 - 256), %r10
    ja .Lio_failed
    subq $4, %r11
    cmpq %r11, %r9
    ja .Lio_failed
    leaq 8(%rsp), %r10
    testb $15, %r10b
    jnz .Lio_failed
    addq $40, %r10
    cmpq %r10, %r9
    jb .Lio_failed
    movl $0, (%r9)
    cmpq $0, 40(%rsp)
    jne .Lio_failed
    # The only admitted buffer is the entire PE .data range below the
    # mailbox. It cannot overlap a DWORD on the caller's stack.
    leaq rot13_data(%rip), %r10
    cmpq %r10, %rdx
    jne .Lio_failed
    leal -1(%r8), %r11d
    cmpl $(rot13_capacity - 1), %r11d
    ja .Lio_failed
    movq %r9, 8(%rsp)
    testl %eax, %eax
    jnz .Lwrite

    movabsq $rot13_stdin, %rax
    cmpq %rax, %rcx
    jne .Lio_failed
    cmpb $-1, rot13_pending(%rip)
    je rot13_eof
    cmpb $0, rot13_pending(%rip)
    jne .Lio_failed
    cmpl $rot13_capacity, %r8d
    jne .Lio_failed
    # The native stubs preserve the other Win64 nonvolatile registers.
    # Three pushes align each System V call site.
    pushq %rdi
    pushq %rsi
    pushq %rdx
    callq anomalous_rite_input_read
rot13_read_returned:
    popq %r10
    popq %rsi
    popq %rdi
    movq %rax, %rdx
    movq anomalous_ny_vessel_line_length(%rip), %r8
    leaq -1(%r8), %rax
    cmpq $(rot13_limit - 1), %rax
    ja .Lio_failed
    xorl %eax, %eax
    jmp .Lcopy

.Lio_failed:
    xorl %eax, %eax
    retq

.Lwrite:
    movabsq $rot13_stdout, %r11
    cmpq %r11, %rcx
    jne .Lio_failed
    cmpl $rot13_limit, %r8d
    ja .Lio_failed
    cmpb rot13_pending(%rip), %r8b
    jne .Lio_failed
    leaq rot13_output(%rip), %r10
.Lcopy:
    # EAX selects the direction. Copy exactly the counted printable
    # bytes, from the native line on read or the PE buffer on write.
    xorl %ecx, %ecx
.Lbyte:
    movb (%rdx,%rcx), %r11b
    cmpb $32, %r11b
    jb .Lio_failed
    cmpb $126, %r11b
    ja .Lio_failed
    movb %r11b, (%r10,%rcx)
    incl %ecx
    cmpl %r8d, %ecx
    jb .Lbyte
    testl %eax, %eax
    jnz .Lconsole
    movb %cl, rot13_pending(%rip)
    jmp .Lcount

.Lconsole:
    # A private terminator adapts WriteFile to the native text rite.
    movb $0, (%r10,%rcx)
    pushq %rdi
    pushq %rsi
    pushq %rcx
    movq %r10, %rdi
    callq anomalous_rite_console_write
rot13_write_returned:
    popq %rcx
    popq %rsi
    popq %rdi
    cmpq %rcx, %rax
    jne .Lio_failed
    movb $-1, rot13_pending(%rip)
.Lcount:
    movq 8(%rsp), %r9
    movl %ecx, (%r9)
    movl $1, %eax
    retq
rot13_eof:
    # The validated output count is already zero. No second native read.
    movl $1, %eax
    retq

rot13_exit_process:
    movl %ecx, %eax
    movq %rax, anomalous_ny_vessel_status(%rip)
    movabsq $rot13_stack_top, %rsp
    jmp .Lvessel_exit

.section .bss.ny_vessel_state,"aw",@nobits
# Zero before input, byte count while waiting for output, -1 at EOF.
rot13_pending: .zero 1
rot13_output: .zero rot13_limit + 1

.section .rot13_code,"ax",@progbits
.global rot13_entry
rot13_entry:
.zero 288
rot13_code_end:
.set rot13_data, rot13_entry + 8192
.section .rot13_imports,"a",@progbits
.global rot13_imports
rot13_imports:
.zero 236
rot13_imports_end:

# Approved addresses sorted by import name, then the seven transfers.
# The zero-initialized buffer has no source bytes in the file.
.section .ny_peer_policy,"a",@progbits
.p2align 3
.global rot13_policy
rot13_policy:
.quad rot13_entry, rot13_imports
.quad rot13_exit_process, rot13_get_std_handle, rot13_read_file
.quad rot13_sleep, rot13_write_file
.long 0, 1024,    0, 288
.long 1,   32, 4096,   8
.long 1,   24, 4104,   8
.long 1,   16, 4112,   8
.long 1,    8, 4120,   8
.long 1,    0, 4128,   8
.long 0, 1576, 4136, 196
rot13_policy_end:
