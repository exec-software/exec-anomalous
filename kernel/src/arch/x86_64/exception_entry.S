.text
.p2align 4

.global x86_64_load_descriptor_tables
.type x86_64_load_descriptor_tables, @function
# System V inputs are RDI = packed GDTR pointer, RSI = code selector,
# RDX = data selector, and RCX = TSS selector. The routine requires CPL 0,
# temporarily uses RAX, reloads every visible segment selector, and balances
# its far-return stack frame before returning to Rust.
x86_64_load_descriptor_tables:
    lgdt (%rdi)
    pushq %rsi
    leaq descriptor_tables_loaded(%rip), %rax
    pushq %rax
    lretq
descriptor_tables_loaded:
    movw %dx, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %ss
    movw %ax, %fs
    movw %ax, %gs
    movw %cx, %ax
    ltr %ax
    retq
.size x86_64_load_descriptor_tables, . - x86_64_load_descriptor_tables

.macro exception_without_error vector
.global x86_64_exception_stub_\vector
.type x86_64_exception_stub_\vector, @function
x86_64_exception_stub_\vector:
    pushq $0
    pushq $\vector
    jmp x86_64_exception_common
.size x86_64_exception_stub_\vector, . - x86_64_exception_stub_\vector
.endm

# The processor supplies an error code only for the vectors assigned to the
# second macro. Every entry leaves vector,error,RIP,CS,RFLAGS at one stable
# prefix; IST or privilege transitions may append old RSP and SS.
.macro exception_with_error vector
.global x86_64_exception_stub_\vector
.type x86_64_exception_stub_\vector, @function
x86_64_exception_stub_\vector:
    pushq $\vector
    jmp x86_64_exception_common
.size x86_64_exception_stub_\vector, . - x86_64_exception_stub_\vector
.endm

exception_without_error 0
exception_without_error 1
exception_without_error 2
exception_without_error 3
exception_without_error 4
exception_without_error 5
exception_without_error 6
exception_without_error 7
exception_with_error 8
exception_without_error 9
exception_with_error 10
exception_with_error 11
exception_with_error 12
exception_with_error 13
exception_with_error 14
exception_without_error 15
exception_without_error 16
exception_with_error 17
exception_without_error 18
exception_without_error 19
exception_without_error 20
exception_with_error 21
exception_without_error 22
exception_without_error 23
exception_without_error 24
exception_without_error 25
exception_without_error 26
exception_without_error 27
exception_without_error 28
exception_with_error 29
exception_with_error 30
exception_without_error 31

.type x86_64_exception_common, @function
# The dispatcher is non-returning, so XMM state does not need restoration.
# General registers are nevertheless captured for attribution. The push order
# is mirrored by exception_frame, RDI receives its base, and RSP is aligned to
# the System V call boundary. Interrupt gates already cleared IF; CLD restores
# the ABI's direction-flag invariant.
x86_64_exception_common:
    cld
    pushq %r15
    pushq %r14
    pushq %r13
    pushq %r12
    pushq %r11
    pushq %r10
    pushq %r9
    pushq %r8
    pushq %rdi
    pushq %rsi
    pushq %rbp
    pushq %rdx
    pushq %rcx
    pushq %rbx
    pushq %rax
    movq %rsp, %rdi
    andq $-16, %rsp
    callq x86_64_exception_dispatch
    ud2
.size x86_64_exception_common, . - x86_64_exception_common

.global x86_64_fault_test_invalid_opcode
.type x86_64_fault_test_invalid_opcode, @function
# This symbol is reachable only through the feature-gated Rust test path. Its
# exact address is armed before entry, and returning would be treated as test
# failure rather than success.
x86_64_fault_test_invalid_opcode:
    ud2
    retq
.size x86_64_fault_test_invalid_opcode, . - x86_64_fault_test_invalid_opcode

.section .note.GNU-stack,"",@progbits
