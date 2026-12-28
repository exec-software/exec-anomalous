# System V bindings for the Ny task. Only the native INT gate can carry a
# request or reply. R10 identifies the request delivered into the Ny region.
.section .text.darwin_entry,"ax",@progbits
.global darwin_veil_start
darwin_veil_start:
    cld
    testq $15, %rsp
    jnz .Lfailed
    movl $0x801000, %edi
    movl $4096, %esi
    callq nyrt_heap_init
    callq __ny_entry
    # Completion resumes only when a second trap arrives. Close the first
    # Ny context before reading that invocation in a fresh context.
    cmpq $42, %rax
    jne .Lfailed
    callq __ny_entry
.Lfailed:
    ud2

.global anomalous_darwin_request
anomalous_darwin_request:
    movl $1, %eax
    int $0xf4
.global darwin_request_return
darwin_request_return:
    movq %r10, .Lsequence(%rip)
    retq

.global anomalous_darwin_complete
anomalous_darwin_complete:
    movq .Lsequence(%rip), %r10
    movl $2, %eax
    int $0xf4
.global darwin_complete_return
darwin_complete_return:
    retq

.global anomalous_darwin_exit
anomalous_darwin_exit:
    movq .Lsequence(%rip), %r10
    movl $3, %eax
    int $0xf4
.global darwin_exit_return
darwin_exit_return:
    ud2

.global anomalous_darwin_retire
.global __ny_host_fail
anomalous_darwin_retire:
__ny_host_fail:
    movl $4, %eax
    int $0xf4
    ud2

.section .bss.darwin,"aw",@nobits
.balign 8
.Lsequence: .zero 8
.section .note.GNU-stack,"",@progbits
