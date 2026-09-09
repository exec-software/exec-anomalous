.text
.p2align 4

.macro external_interrupt vector
.global x86_64_interrupt_stub_\vector
.type x86_64_interrupt_stub_\vector, @function
x86_64_interrupt_stub_\vector:
    pushq $0
    pushq $\vector
    jmp x86_64_interrupt_common
.size x86_64_interrupt_stub_\vector, . - x86_64_interrupt_stub_\vector
.endm

external_interrupt 32
external_interrupt 33
external_interrupt 34
external_interrupt 35
external_interrupt 36
external_interrupt 37
external_interrupt 38
external_interrupt 39
external_interrupt 40
external_interrupt 41
external_interrupt 42
external_interrupt 43
external_interrupt 44
external_interrupt 45
external_interrupt 46
external_interrupt 47

.type x86_64_interrupt_common, @function
# The x86_64-unknown-none target disables its red zone and all SIMD. Save every
# general register around the returning Rust dispatcher. R12 retains the exact
# pre-alignment frame pointer according to the System V callee-save contract.
# The hardware-pushed RFLAGS word restores the interrupted direction and
# interrupt flags through IRETQ; CLD establishes Rust's direction invariant.
x86_64_interrupt_common:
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
    movq %rsp, %r12
    movq %rsp, %rdi
    andq $-16, %rsp
    callq x86_64_interrupt_dispatch
    movq %r12, %rsp
    popq %rax
    popq %rbx
    popq %rcx
    popq %rdx
    popq %rbp
    popq %rsi
    popq %rdi
    popq %r8
    popq %r9
    popq %r10
    popq %r11
    popq %r12
    popq %r13
    popq %r14
    popq %r15
    addq $16, %rsp
    iretq
.size x86_64_interrupt_common, . - x86_64_interrupt_common

.section .note.GNU-stack,"",@progbits
