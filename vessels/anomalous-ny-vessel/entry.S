# The Anomalous-owned half of a Ny vessel.
#
# Ny supplies a freestanding object that publishes __ny_entry and imports the
# native runtime hooks the shipped archive satisfies, plus the host symbols this
# file defines. It knows nothing about mailboxes or interrupt vectors, and under
# ADR 0019 it should not: that ABI is ours and is unstable pre-alpha. This file
# is the whole of the binding.
#
# What changed from the first vessel: Ny now issues the rite itself. The
# console write is a symbol Ny declares with @interop("host") and calls from
# inside its own control flow, so the vessel decides when to speak and can read
# the result back and act on it. The surrounding entry installs the region,
# runs Ny, and exits with what Ny returned.
#
# What changed again: a second operation. The input read is the first rite
# whose reply carries a payload, and the first to bring Ny data the vessel
# could not have contained -- Ny asks for a line, is given one, composes an
# answer around it in the region, and speaks that. Of the three writes, two
# carry bytes Ny built in the region and one carries a constant from its own
# image, which is what the fixture's region checks distinguish.
#
# And again: Ny can now fail. `__ny_host_fail` here replaces the archive's
# weak no-op, so an allocation this vessel cannot satisfy leaves as a rite
# rather than as a user task spinning where nothing can see it.
#
# Register discipline: the gate requires every GPR but R15 to be zero, so the
# stub saves the System V callee-saved registers before zeroing them and
# restores them afterwards. Nothing survives a submission in a register, so
# anything needed across one lives in the vessel's own writable cell.

.set vessel_rite_gate_vector, 0xf3
.set vessel_mailbox_address, 0x0000600000005000
.set vessel_arena_address, 0x0000600000004000
.set vessel_arena_size, 0x1000

.set rite_call_header_size, 0
.set rite_call_operation, 2
.set rite_call_payload_kind, 4
.set rite_call_reserved, 6
.set rite_call_rights_present, 8
.set rite_call_payload_size, 16
.set rite_call_payload_limit, 20
.set rite_call_trace_id, 24
.set rite_call_size, 40
.set rite_payload, rite_call_size

.set rite_reply_header_size, 0
.set rite_reply_status, 2
.set rite_reply_payload_kind, 4
.set rite_reply_reserved, 6
.set rite_reply_payload_size, 8
.set rite_reply_reserved_2, 12
.set rite_reply_sequence, 16
.set rite_reply_trace_id, 24
.set rite_reply_size, 40

.set rite_operation_console_write, 1
.set rite_operation_task_exit, 3
.set rite_operation_session_input_read, 6
.set rite_operation_task_yield, 4
# The three link operations (ADR 0176). A program may participate in the chain
# and may not decide it: there is no operation here that admits an exposure,
# binds two endpoints, or rules what a purpose may use, because a rite is
# exactly what an unattended program can issue at three in the morning.
.set rite_operation_port_declare, 9
.set rite_operation_endpoint_send, 10
.set rite_operation_endpoint_receive, 11
# Drawing. The rite carries a rectangle and its pixels, which is a damage
# region -- exactly what oculus.lattice.present produces and
# oculus.lattice.painting cuts to fit. Until this stub existed the kernel could
# draw and a Ny vessel could not ask it to: display_update was proven by a Rust
# vessel and had no Ny path at all.
.set rite_operation_display_update, 5

.set rite_payload_none, 0
.set rite_payload_utf8_text, 1
.set rite_payload_exit_status, 4
.set rite_payload_session_input_request, 6
.set rite_payload_session_input_delivery, 7
.set rite_payload_port_declaration, 11
.set rite_payload_bonded_value, 12
.set rite_payload_purposed_request, 13
.set rite_payload_port_reference, 14
.set rite_payload_purposed_delivery, 15
.set rite_payload_display_patch, 5

.set rite_right_console_write, 0x01
.set rite_right_task_exit, 0x04
.set rite_right_session_input_read, 0x20
.set rite_right_task_yield, 0x08
.set rite_right_port_declare, 0x100
.set rite_right_endpoint_send, 0x200
.set rite_right_endpoint_receive, 0x400
.set rite_right_display_update, 0x10

.set rite_status_ok, 0
.set rite_status_denied, 2

# Offsets inside the link bodies. All begin with size and version.
# The receive request puts its purpose in place of the reserved word.
.set link_body_size, 0
.set link_body_version, 2
.set link_body_reserved, 4
.set link_version_1, 1

.set port_declaration_endpoint_slot, 8
.set port_declaration_endpoint_generation, 16
.set port_declaration_tags, 24
.set port_declaration_size, 32

.set port_reference_port_slot, 8
.set port_reference_port_generation, 16
.set port_reference_size, 24

.set bonded_value_bond_slot, 8
.set bonded_value_bond_generation, 16
.set bonded_value_port_slot, 24
.set bonded_value_port_generation, 32
.set bonded_value_size, 40

.set purposed_request_purpose, 4
.set purposed_request_endpoint_slot, 8
.set purposed_request_endpoint_generation, 16
.set purposed_request_size, 24
.set link_text_capacity, 32

# The trace words for the link rites, so a transcript can tell them apart.
.set vessel_declare_trace, 0x4c494e4b44454331
.set vessel_send_trace, 0x4c494e4b53454e31
.set vessel_receive_trace, 0x4c494e4b52454331

# The status this vessel exits with when Ny fails inside it, and when it
# fails with nothing to say. Neither can collide with a value Ny returns.
.set vessel_failure_status, 70
.set vessel_silent_failure_status, 71
# What the peer exits with, so a transcript cannot confuse its exit with
# either of the vessel's.
.set vessel_peer_status, 55

# The session-input request and delivery bodies, version 1. Their field
# offsets are stated here rather than derived, because this file is the only
# place in the vessel that knows the ABI has a shape at all.
.set vessel_input_version_1, 1
.set vessel_input_wait_if_empty, 1
.set vessel_input_action_insert_text, 1
.set vessel_input_origin_human_text, 1
.set vessel_input_text_capacity, 256
.set vessel_input_request_size, 16
.set vessel_input_delivery_size, 280

.set vessel_input_request_structure_size, rite_payload + 0
.set vessel_input_request_version, rite_payload + 2
.set vessel_input_request_flags, rite_payload + 4
.set vessel_input_request_reply_capacity, rite_payload + 8
.set vessel_input_request_reserved, rite_payload + 12

.set vessel_input_delivery_structure_size, rite_payload + 0
.set vessel_input_delivery_version, rite_payload + 2
.set vessel_input_delivery_action, rite_payload + 4
.set vessel_input_delivery_origin, rite_payload + 6
.set vessel_input_delivery_text_size, rite_payload + 8
.set vessel_input_delivery_erase_count, rite_payload + 10
.set vessel_input_delivery_reserved, rite_payload + 12
.set vessel_input_delivery_sequence, rite_payload + 16
.set vessel_input_delivery_text, rite_payload + 24

.set rite_transport_payload_limit, 4056
.set rite_sanitized_flags, 0x02

.set vessel_console_trace, 0x4e59564553534c31
.set vessel_exit_trace, 0x4e59564553534c32
.set vessel_input_trace, 0x4e59564553534c33
.set vessel_yield_trace, 0x4e59564553534c34
.set vessel_display_trace, 0x4e59564553534c35

# rite_display_patch_v1, field by field. Read out of the real struct bytes
# rather than from its declaration order -- the fields are private, so a
# transmute of a constructed patch is the only honest way to learn the layout,
# and guessing at it would be a silent corruption rather than a build error.
.set display_patch_structure_size, 0
.set display_patch_version, 2
.set display_patch_flags, 4
.set display_patch_x, 8
.set display_patch_y, 12
.set display_patch_width, 16
.set display_patch_height, 20
.set display_patch_row_bytes, 24
.set display_patch_pixel_format, 28
.set display_patch_reserved, 30
.set display_patch_pixel_byte_length, 32
.set display_patch_reserved_2, 36
.set display_patch_header_size, 40
# RGB8, tightly packed, three bytes a pixel.
.set display_patch_pixel_format_rgb8, 1
.set display_patch_version_1, 1
# The payload cap less the header. Mirrored from anomalous-abi's
# rite_display_patch_pixel_capacity; oculus.lattice.painting mirrors the pixel
# count derived from it, and both drift together or not at all.
.set display_patch_pixel_capacity, 4016

# Every GPR but R15 is zero at the gate, so the dispatcher validates a
# complete frame rather than trusting ambient register state.
# Share the scrubber to keep the mixed Ny/Matrix image inside its two
# pages. The return restores RSP and leaves flags alone. Keep each INT
# inline so that every gate still resumes at its own inspected address.
.macro vessel_submit
    callq .Lvessel_scrub
    int $vessel_rite_gate_vector
.endm

.section .text.ny_vessel_rite,"ax",@progbits
.p2align 4
.Lvessel_scrub:
    xorq %rax, %rax
    xorq %rbx, %rbx
    xorq %rcx, %rcx
    xorq %rdx, %rdx
    xorq %rbp, %rbp
    xorq %rsi, %rsi
    xorq %rdi, %rdi
    xorq %r8, %r8
    xorq %r9, %r9
    xorq %r10, %r10
    xorq %r11, %r11
    xorq %r12, %r12
    xorq %r13, %r13
    xorq %r14, %r14
    pushq $rite_sanitized_flags
    popfq
    retq

# Every reply must match its own request, including rejected calls.
# RAX carries the expected trace. No accepted envelope authorizes a
# particular payload shape until its caller checks the kind and size.
.Lvessel_envelope:
    cmpw $rite_reply_size, rite_reply_header_size(%r15)
    jne .Lvessel_invalid
    cmpw $0, rite_reply_reserved(%r15)
    jne .Lvessel_invalid
    cmpl $0, rite_reply_reserved_2(%r15)
    jne .Lvessel_invalid
    cmpq %rax, rite_reply_trace_id(%r15)
    jne .Lvessel_invalid
    cmpq %rax, rite_reply_trace_id + 8(%r15)
    jne .Lvessel_invalid
    retq

.Lvessel_ack:
    callq .Lvessel_envelope
    cmpw $rite_status_ok, rite_reply_status(%r15)
    jne .Lvessel_invalid
.Lvessel_empty:
    cmpw $rite_payload_none, rite_reply_payload_kind(%r15)
    jne .Lvessel_invalid
    cmpl $0, rite_reply_payload_size(%r15)
    jne .Lvessel_invalid
    retq

# long anomalous_rite_console_write(const char *message)
#
# The symbol Ny declares with @interop("host"). It takes a pointer to
# NUL-terminated bytes -- which is what a Ny `text` is natively -- copies them
# into the mailbox payload through the runtime rather than libc, submits one
# console_write, and returns the number of bytes committed so the vessel can
# check its own rite succeeded.
.global anomalous_rite_console_write
.type anomalous_rite_console_write, @function
anomalous_rite_console_write:
    pushq %rbx
    pushq %rbp
    pushq %r12
    pushq %r13
    pushq %r14
    pushq %r15
    # One more qword so the stack is 16-byte aligned at the calls below; the
    # entry offset plus six saved registers leaves it eight short.
    pushq %rax

    testq %rdi, %rdi
    jz .Lvessel_invalid
    movq %rdi, %r12
    callq nyrt_str_length
    # Refuse an empty or oversized message here rather than submitting one the
    # kernel would have to reject.
    testq %rax, %rax
    jz .Lvessel_invalid
    cmpq $rite_transport_payload_limit, %rax
    ja .Lvessel_invalid
    movq %rax, anomalous_ny_vessel_length(%rip)

    movabsq $vessel_mailbox_address, %r15
    leaq rite_payload(%r15), %rdi
    movq %r12, %rsi
    movq %rax, %rdx
    callq nyrt_mem_copy

    movabsq $vessel_mailbox_address, %r15
    movq anomalous_ny_vessel_length(%rip), %rcx
    movw $rite_call_size, rite_call_header_size(%r15)
    movw $rite_operation_console_write, rite_call_operation(%r15)
    movw $rite_payload_utf8_text, rite_call_payload_kind(%r15)
    movw $0, rite_call_reserved(%r15)
    movq $rite_right_console_write, rite_call_rights_present(%r15)
    movl %ecx, rite_call_payload_size(%r15)
    movl %ecx, rite_call_payload_limit(%r15)
    movabsq $vessel_console_trace, %rax
    movq %rax, rite_call_trace_id(%r15)
    movq %rax, rite_call_trace_id + 8(%r15)
    vessel_submit
.global anomalous_ny_vessel_console_return
anomalous_ny_vessel_console_return:
    movabsq $vessel_console_trace, %rax
    callq .Lvessel_ack
    # The committed length comes back from the vessel's own cell, because the
    # submission cleared every register that could have carried it.
    movq anomalous_ny_vessel_length(%rip), %rax
    movq %rax, %rbx
    popq %rax
    movq %rbx, %rax
    popq %r15
    popq %r14
    popq %r13
    popq %r12
    popq %rbp
    popq %rbx
    retq
.size anomalous_rite_console_write, . - anomalous_rite_console_write

# long anomalous_rite_display_fill(long x, long y, long width, long height,
#                                  long colour)
#
# Drawing, from Ny. The rite takes a rectangle and the pixels that fill it --
# a damage region, which is what the lattice already computes.
#
# Until this existed the kernel could draw and a Ny vessel could not ask it to.
# display_update was proven by a Rust vessel and had no Ny path, so the whole
# Matrix side of the windowing layer could resolve an arrangement, work out
# what changed and cut it into rite-sized pieces, and then had nothing to hand
# them to.
#
# Everything is checked here that can be checked here, because a refusal from
# the kernel arrives per patch. A frame is hundreds of patches, so one bad
# field does not fail a frame -- it draws most of one and leaves a hole, which
# is far harder to attribute than a refusal at the first call.
#
# The colour is 0x00RRGGBB and the body is filled with it here, rather than
# taken from the caller as a buffer of pixels. That is a real limit and it is
# deliberate: no array has ever crossed @interop in this tree, only i64 and
# text, so a pixel buffer would mean inventing an array ABI in assembly as a
# side effect of wanting to draw -- and Ny has no idiomatic way to build
# arbitrary bytes as a text either, which would have made a pixels-as-text
# entry unreachable from Ny while looking perfectly reachable. A flat fill is
# narrower, and it is the shape most repaints actually are: a cleared pane, a
# window background, the flat chrome behind everything else.
#
# The general path, where a caller hands over pixels it computed, needs that
# array interop ABI, and it needs it decided rather than guessed. Recorded as
# owed in ADR 0179 instead of half-built here.
#
# Returns the number of pixel bytes submitted, or -1 if the request was
# malformed. A refusal is a value Ny can test.
.global anomalous_rite_display_fill
.type anomalous_rite_display_fill, @function
anomalous_rite_display_fill:
    pushq %rbx
    pushq %rbp
    pushq %r12
    pushq %r13
    pushq %r14
    pushq %r15
    # Align to 16 before the calls below, as the console stub does.
    pushq %rax

    movq %r8, %r12

    # A rectangle with no area draws nothing and is a caller error rather than
    # a no-op: the planner never produces one, so receiving one means the
    # caller is not the planner.
    testq %rdx, %rdx
    jle .Lvessel_display_refused
    testq %rcx, %rcx
    jle .Lvessel_display_refused
    # Negative or out-of-range coordinates cannot be expressed in the header's
    # unsigned 32-bit fields.
    testq %rdi, %rdi
    js .Lvessel_display_refused
    testq %rsi, %rsi
    js .Lvessel_display_refused
    # Does it fit the header's unsigned 32-bit field? Tested by the high word
    # rather than by comparison: 0xffffffff is not a signed 32-bit immediate,
    # so cmpq cannot carry it, and narrowing the bound to 0x7fffffff to make it
    # fit would refuse half the representable range for the assembler's
    # convenience.
    movq %rdi, %rax
    shrq $32, %rax
    jnz .Lvessel_display_refused
    movq %rsi, %rax
    shrq $32, %rax
    jnz .Lvessel_display_refused

    movq %rdi, %rbx
    movq %rsi, %rbp
    movq %rdx, %r13
    movq %rcx, %r14

    # row_bytes = width * 3, and the body is row_bytes * height. Both are
    # bounded by the capacity check that follows, so neither can overflow 32
    # bits by the time it is stored.
    movq %r13, %rax
    imulq $3, %rax, %rax
    cmpq $display_patch_pixel_capacity, %rax
    ja .Lvessel_display_refused
    movq %rax, anomalous_ny_vessel_row_bytes(%rip)
    imulq %r14, %rax
    cmpq $display_patch_pixel_capacity, %rax
    ja .Lvessel_display_refused
    movq %rax, anomalous_ny_vessel_body_length(%rip)

    # Only the low 24 bits of the colour mean anything; a caller passing more
    # has misunderstood the format, and silently masking it would hide that.
    movq %r12, %rax
    shrq $24, %rax
    jnz .Lvessel_display_refused

    # Write the body. Three bytes a pixel, most significant first, so the
    # colour reads the way it is written: 0xff0000 is red.
    movabsq $vessel_mailbox_address, %r15
    leaq rite_payload + display_patch_header_size(%r15), %rdi
    movq anomalous_ny_vessel_body_length(%rip), %rcx
.Lvessel_fill_pixel:
    movq %r12, %rax
    shrq $16, %rax
    movb %al, (%rdi)
    movq %r12, %rax
    shrq $8, %rax
    movb %al, 1(%rdi)
    movb %r12b, 2(%rdi)
    addq $3, %rdi
    subq $3, %rcx
    jnz .Lvessel_fill_pixel

    movabsq $vessel_mailbox_address, %r15
    # The patch header, in the layout the kernel reads.
    movw $display_patch_header_size, rite_payload + display_patch_structure_size(%r15)
    movw $display_patch_version_1, rite_payload + display_patch_version(%r15)
    movl $0, rite_payload + display_patch_flags(%r15)
    movl %ebx, rite_payload + display_patch_x(%r15)
    movl %ebp, rite_payload + display_patch_y(%r15)
    movl %r13d, rite_payload + display_patch_width(%r15)
    movl %r14d, rite_payload + display_patch_height(%r15)
    movq anomalous_ny_vessel_row_bytes(%rip), %rax
    movl %eax, rite_payload + display_patch_row_bytes(%r15)
    movw $display_patch_pixel_format_rgb8, rite_payload + display_patch_pixel_format(%r15)
    movw $0, rite_payload + display_patch_reserved(%r15)
    movq anomalous_ny_vessel_body_length(%rip), %rax
    movl %eax, rite_payload + display_patch_pixel_byte_length(%r15)
    movl $0, rite_payload + display_patch_reserved_2(%r15)

    # The call itself. payload_size counts the header and the body together.
    movq anomalous_ny_vessel_body_length(%rip), %rcx
    addq $display_patch_header_size, %rcx
    movw $rite_call_size, rite_call_header_size(%r15)
    movw $rite_operation_display_update, rite_call_operation(%r15)
    movw $rite_payload_display_patch, rite_call_payload_kind(%r15)
    movw $0, rite_call_reserved(%r15)
    movq $rite_right_display_update, rite_call_rights_present(%r15)
    movl %ecx, rite_call_payload_size(%r15)
    movl %ecx, rite_call_payload_limit(%r15)
    movabsq $vessel_display_trace, %rax
    movq %rax, rite_call_trace_id(%r15)
    movq %rax, rite_call_trace_id + 8(%r15)
    vessel_submit
.global anomalous_ny_vessel_fill_return
anomalous_ny_vessel_fill_return:
    movabsq $vessel_display_trace, %rax
    callq .Lvessel_ack
    # Read back from the vessel's own cell: submission cleared every register
    # that could have carried it.
    movq anomalous_ny_vessel_body_length(%rip), %rax
    movq %rax, %rbx
    popq %rax
    movq %rbx, %rax
    popq %r15
    popq %r14
    popq %r13
    popq %r12
    popq %rbp
    popq %rbx
    retq
# A malformed request answers rather than traps, which is the one place this
# binding differs from its other stubs. The console stub treats a bad argument
# as a binding bug and executes ud2, and that is right for it: there is one
# caller and a bad length there means the stub itself is wrong.
#
# Geometry is not like that. A rectangle arrives from a layout that was
# computed, and the interesting case -- a region that resolved to nothing --
# is a thing a correct caller can produce. A vessel that cannot tell "I asked
# for something impossible" from "the machine stopped" cannot do anything
# sensible about the first, so the refusal is a value, as link 1's is.
.Lvessel_display_refused:
    # Discard the alignment qword; every refusal above happens after the
    # prologue and before anything else touches the stack.
    popq %rax
    movq $-1, %rax
    popq %r15
    popq %r14
    popq %r13
    popq %r12
    popq %rbp
    popq %rbx
    retq
.size anomalous_rite_display_fill, . - anomalous_rite_display_fill

# Link bodies are copied through one private mailbox. The references name
# generation-one endpoints and bonds installed by the host at bring-up.
# The link profile carries 1..32 printable ASCII bytes, so a refused receive
# can return empty text without ambiguity. All three gates preserve the
# System V callee-saved registers and align the stack for the reply checker.
.macro link_enter
    pushq %rbx
    pushq %rbp
    pushq %r12
    pushq %r13
    pushq %r14
    pushq %r15
    pushq %rax
    movabsq $vessel_mailbox_address, %r15
.endm

.Llink_return:
    popq %rcx
    popq %r15
    popq %r14
    popq %r13
    popq %r12
    popq %rbp
    popq %rbx
    retq

# EDX carries the exact size, including any value bytes. Each operation
# still needs its own gate site so the kernel can check the saved RIP.
.macro link_submit operation, kind, right, trace
    movw $rite_call_size, rite_call_header_size(%r15)
    movw $\operation, rite_call_operation(%r15)
    movw $\kind, rite_call_payload_kind(%r15)
    movw $0, rite_call_reserved(%r15)
    movq $\right, rite_call_rights_present(%r15)
    movl %edx, rite_call_payload_size(%r15)
    movl %edx, rite_call_payload_limit(%r15)
    movabsq $\trace, %rax
    movq %rax, rite_call_trace_id(%r15)
    movq %rax, rite_call_trace_id + 8(%r15)
    vessel_submit
.endm

# RAX names the expected trace. Check the envelope even on refusal. Only
# an explicit payload-free denial sets carry. An unexpected status, stale
# sequence or malformed answer fails the vessel rather than feigning denial.
.Llink_reply:
    callq .Lvessel_envelope
    movq rite_reply_sequence(%r15), %rcx
    cmpq .Llink_sequence(%rip), %rcx
    jbe .Lvessel_invalid
    movq %rcx, .Llink_sequence(%rip)
    cmpw $rite_status_ok, rite_reply_status(%r15)
    je .Llink_ok
    cmpw $rite_status_denied, rite_reply_status(%r15)
    jne .Lvessel_invalid
    callq .Lvessel_empty
    stc
    retq
.Llink_ok:
    clc
    retq

# Return the port slot, retaining its generation for the next send.
# A refusal invalidates the previous reference and returns -1.
.global anomalous_rite_port_declare
.type anomalous_rite_port_declare, @function
anomalous_rite_port_declare:
    link_enter
    movw $port_declaration_size, rite_payload + link_body_size(%r15)
    movw $link_version_1, rite_payload + link_body_version(%r15)
    movl $0, rite_payload + link_body_reserved(%r15)
    movq %rdi, rite_payload + port_declaration_endpoint_slot(%r15)
    movq $1, rite_payload + port_declaration_endpoint_generation(%r15)
    movq %rsi, rite_payload + port_declaration_tags(%r15)
    movl $port_declaration_size, %edx
    link_submit rite_operation_port_declare, rite_payload_port_declaration, rite_right_port_declare, vessel_declare_trace
.global anomalous_ny_vessel_declare_return
anomalous_ny_vessel_declare_return:
    movabsq $vessel_declare_trace, %rax
    callq .Llink_reply
    jc .Ldeclare_denied
    cmpw $rite_payload_port_reference, rite_reply_payload_kind(%r15)
    jne .Lvessel_invalid
    cmpl $port_reference_size, rite_reply_payload_size(%r15)
    jne .Lvessel_invalid
    cmpw $port_reference_size, rite_payload + link_body_size(%r15)
    jne .Lvessel_invalid
    cmpw $link_version_1, rite_payload + link_body_version(%r15)
    jne .Lvessel_invalid
    cmpl $0, rite_payload + link_body_reserved(%r15)
    jne .Lvessel_invalid
    movq rite_payload + port_reference_port_generation(%r15), %rcx
    cmpq $1, %rcx
    jne .Lvessel_invalid
    movq rite_payload + port_reference_port_slot(%r15), %rax
    testq %rax, %rax
    js .Lvessel_invalid
    movq %rax, anomalous_ny_vessel_port_slot(%rip)
    movq %rcx, anomalous_ny_vessel_port_generation(%rip)
    jmp .Llink_return
.Ldeclare_denied:
    movq $0, anomalous_ny_vessel_port_generation(%rip)
    movq $-1, %rax
    jmp .Llink_return
.size anomalous_rite_port_declare, . - anomalous_rite_port_declare

# Send the caller's text through the current port. There is deliberately
# no caller-supplied label. Reject a missing port or invalid text locally.
.global anomalous_rite_endpoint_send
.type anomalous_rite_endpoint_send, @function
anomalous_rite_endpoint_send:
    link_enter
    movq anomalous_ny_vessel_port_generation(%rip), %rax
    testq %rax, %rax
    jz .Lsend_refused
    movw $bonded_value_size, rite_payload + link_body_size(%r15)
    movw $link_version_1, rite_payload + link_body_version(%r15)
    movl $0, rite_payload + link_body_reserved(%r15)
    movq %rdi, rite_payload + bonded_value_bond_slot(%r15)
    movq $1, rite_payload + bonded_value_bond_generation(%r15)
    movq anomalous_ny_vessel_port_slot(%rip), %rbx
    movq %rbx, rite_payload + bonded_value_port_slot(%r15)
    movq %rax, rite_payload + bonded_value_port_generation(%r15)
    xorl %edx, %edx
.Lsend_copy:
    movb (%rsi,%rdx), %al
    testb %al, %al
    jz .Lsend_ready
    cmpl $link_text_capacity, %edx
    jae .Lsend_refused
    cmpb $32, %al
    jb .Lsend_refused
    cmpb $126, %al
    ja .Lsend_refused
    movb %al, rite_payload + bonded_value_size(%r15,%rdx)
    incl %edx
    jmp .Lsend_copy
.Lsend_ready:
    testl %edx, %edx
    jz .Lsend_refused
    addl $bonded_value_size, %edx
    link_submit rite_operation_endpoint_send, rite_payload_bonded_value, rite_right_endpoint_send, vessel_send_trace
.global anomalous_ny_vessel_send_return
anomalous_ny_vessel_send_return:
    movabsq $vessel_send_trace, %rax
    callq .Llink_reply
    jc .Lsend_refused
    callq .Lvessel_empty
    movl $1, %eax
    jmp .Llink_return
.Lsend_refused:
    xorl %eax, %eax
    jmp .Llink_return
.size anomalous_rite_endpoint_send, . - anomalous_rite_endpoint_send

# A receive carries a u32 purpose. Never narrow a larger value into a
# different valid purpose. A successful reply is the value itself, without
# a second header. Copy into the vessel's own cell before exposing Ny text.
.global anomalous_rite_endpoint_receive
.type anomalous_rite_endpoint_receive, @function
anomalous_rite_endpoint_receive:
    link_enter
    movl %esi, %eax
    cmpq %rax, %rsi
    jne .Lvessel_invalid
    movw $purposed_request_size, rite_payload + link_body_size(%r15)
    movw $link_version_1, rite_payload + link_body_version(%r15)
    movl %esi, rite_payload + purposed_request_purpose(%r15)
    movq %rdi, rite_payload + purposed_request_endpoint_slot(%r15)
    movq $1, rite_payload + purposed_request_endpoint_generation(%r15)
    movl $purposed_request_size, %edx
    link_submit rite_operation_endpoint_receive, rite_payload_purposed_request, rite_right_endpoint_receive, vessel_receive_trace
.global anomalous_ny_vessel_receive_return
anomalous_ny_vessel_receive_return:
    movabsq $vessel_receive_trace, %rax
    callq .Llink_reply
    leaq .Llink_text(%rip), %rax
    movl $0, %edx
    jc .Lreceive_done
    cmpw $rite_payload_purposed_delivery, rite_reply_payload_kind(%r15)
    jne .Lvessel_invalid
    movl rite_reply_payload_size(%r15), %ecx
    testl %ecx, %ecx
    jz .Lvessel_invalid
    cmpl $link_text_capacity, %ecx
    ja .Lvessel_invalid
.Lreceive_copy:
    movb rite_payload(%r15,%rdx), %bl
    cmpb $32, %bl
    jb .Lvessel_invalid
    cmpb $126, %bl
    ja .Lvessel_invalid
    movb %bl, (%rax,%rdx)
    incl %edx
    cmpl %ecx, %edx
    jb .Lreceive_copy
.Lreceive_done:
    movb $0, (%rax,%rdx)
    jmp .Llink_return
.size anomalous_rite_endpoint_receive, . - anomalous_rite_endpoint_receive

# The Ny caller supplies both values. Require their terminators to agree
# too, so a delivered prefix cannot pass for the text that was offered.
.global anomalous_vessel_text_equal
.type anomalous_vessel_text_equal, @function
anomalous_vessel_text_equal:
    xorl %eax, %eax
    xorl %ecx, %ecx
.Lequal_next:
    movb (%rdi,%rcx), %dl
    cmpb (%rsi,%rcx), %dl
    jne .Lequal_done
    testb %dl, %dl
    jz .Lequal_match
    incl %ecx
    cmpl $link_text_capacity, %ecx
    jbe .Lequal_next
    retq
.Lequal_match:
    incl %eax
.Lequal_done:
    retq
.size anomalous_vessel_text_equal, . - anomalous_vessel_text_equal

# const char *anomalous_rite_input_read(void)
#
# The second symbol Ny declares with @interop("host"), and the first rite whose
# reply carries a payload. It submits one session_input_read with wait_if_empty
# set -- this vessel has nothing to do until it is answered, and polling would
# burn a quantum to learn nothing -- validates the delivery, copies the private
# text into the vessel's own cell, terminates it, and returns a pointer to that
# cell, which is what a Ny `text` is natively.
#
# Ny never sees the mailbox. The bytes are copied out of it before the pointer
# Ny receives exists, so the delivery can be answered and the mailbox reused
# without anything Ny holds becoming stale.
.global anomalous_rite_input_read
.type anomalous_rite_input_read, @function
anomalous_rite_input_read:
    pushq %rbx
    pushq %rbp
    pushq %r12
    pushq %r13
    pushq %r14
    pushq %r15
    # One more qword so the stack is 16-byte aligned at the call below; the
    # entry offset plus six saved registers leaves it eight short.
    pushq %rax

    movabsq $vessel_mailbox_address, %r15
    movw $rite_call_size, rite_call_header_size(%r15)
    movw $rite_operation_session_input_read, rite_call_operation(%r15)
    movw $rite_payload_session_input_request, rite_call_payload_kind(%r15)
    movw $0, rite_call_reserved(%r15)
    movq $rite_right_session_input_read, rite_call_rights_present(%r15)
    movl $vessel_input_request_size, rite_call_payload_size(%r15)
    movl $vessel_input_request_size, rite_call_payload_limit(%r15)
    movabsq $vessel_input_trace, %rax
    movq %rax, rite_call_trace_id(%r15)
    movq %rax, rite_call_trace_id + 8(%r15)
    movw $vessel_input_request_size, vessel_input_request_structure_size(%r15)
    movw $vessel_input_version_1, vessel_input_request_version(%r15)
    movl $vessel_input_wait_if_empty, vessel_input_request_flags(%r15)
    movl $vessel_input_delivery_size, vessel_input_request_reply_capacity(%r15)
    movl $0, vessel_input_request_reserved(%r15)
    vessel_submit
.global anomalous_ny_vessel_input_return
anomalous_ny_vessel_input_return:
    movabsq $vessel_input_trace, %rax
    callq .Lvessel_envelope
    cmpw $rite_status_ok, rite_reply_status(%r15)
    jne .Lvessel_invalid
    cmpw $rite_payload_session_input_delivery, rite_reply_payload_kind(%r15)
    jne .Lvessel_invalid
    cmpl $vessel_input_delivery_size, rite_reply_payload_size(%r15)
    jne .Lvessel_invalid

    # The delivery body. This vessel understands inserted text from a human
    # session and nothing else; every other action, origin or version is a
    # reply it was not written to read, not a reply it should guess at.
    cmpw $vessel_input_delivery_size, vessel_input_delivery_structure_size(%r15)
    jne .Lvessel_invalid
    cmpw $vessel_input_version_1, vessel_input_delivery_version(%r15)
    jne .Lvessel_invalid
    cmpw $vessel_input_action_insert_text, vessel_input_delivery_action(%r15)
    jne .Lvessel_invalid
    cmpw $vessel_input_origin_human_text, vessel_input_delivery_origin(%r15)
    jne .Lvessel_invalid
    cmpw $0, vessel_input_delivery_erase_count(%r15)
    jne .Lvessel_invalid
    cmpl $0, vessel_input_delivery_reserved(%r15)
    jne .Lvessel_invalid
    cmpq $0, vessel_input_delivery_sequence(%r15)
    je .Lvessel_invalid

    # The delivery states a length; a Ny text is terminated. The copy and the
    # terminator are what turn one into the other.
    movzwl vessel_input_delivery_text_size(%r15), %ecx
    testl %ecx, %ecx
    jz .Lvessel_invalid
    cmpl $vessel_input_text_capacity, %ecx
    ja .Lvessel_invalid
    movq %rcx, anomalous_ny_vessel_line_length(%rip)
    leaq anomalous_ny_vessel_line(%rip), %rdi
    leaq vessel_input_delivery_text(%r15), %rsi
    movq %rcx, %rdx
    callq nyrt_mem_copy
    # The length comes back from the vessel's own cell: nyrt_mem_copy is free
    # to clobber every caller-saved register, RCX among them.
    movq anomalous_ny_vessel_line_length(%rip), %rcx
    leaq anomalous_ny_vessel_line(%rip), %rax
    movb $0, (%rax, %rcx)

    popq %rcx
    popq %r15
    popq %r14
    popq %r13
    popq %r12
    popq %rbp
    popq %rbx
    # Computed after the restores so no saved register has to carry it.
    leaq anomalous_ny_vessel_line(%rip), %rax
    retq
.size anomalous_rite_input_read, . - anomalous_rite_input_read

# long anomalous_rite_yield(void)
#
# Gives up the processor in the middle of Ny's own work and returns how many
# times this vessel has done so. The kernel may run another task before this
# returns; nothing here can tell, and nothing here needs to -- what the vessel
# holds lives in its own pages and its own stack, and the gate restores every
# register from the frame it saved.
#
# The private scrubber and reply checker use only integer registers and
# call no external code, so this stub needs no alignment padding.
.global anomalous_rite_yield
.type anomalous_rite_yield, @function
anomalous_rite_yield:
    pushq %rbx
    pushq %rbp
    pushq %r12
    pushq %r13
    pushq %r14
    pushq %r15

    movabsq $vessel_mailbox_address, %r15
    movw $rite_call_size, rite_call_header_size(%r15)
    movw $rite_operation_task_yield, rite_call_operation(%r15)
    movw $rite_payload_none, rite_call_payload_kind(%r15)
    movw $0, rite_call_reserved(%r15)
    movq $rite_right_task_yield, rite_call_rights_present(%r15)
    movl $0, rite_call_payload_size(%r15)
    movl $0, rite_call_payload_limit(%r15)
    movabsq $vessel_yield_trace, %rax
    movq %rax, rite_call_trace_id(%r15)
    movq %rax, rite_call_trace_id + 8(%r15)
    vessel_submit
.global anomalous_ny_vessel_yield_return
anomalous_ny_vessel_yield_return:
    movabsq $vessel_yield_trace, %rax
    callq .Lvessel_ack
    incq anomalous_ny_vessel_yields(%rip)

    popq %r15
    popq %r14
    popq %r13
    popq %r12
    popq %rbp
    popq %rbx
    movq anomalous_ny_vessel_yields(%rip), %rax
    retq
.size anomalous_rite_yield, . - anomalous_rite_yield

# long anomalous_vessel_mode(void)
#
# Not a rite. The host writes this cell before the vessel is entered, exactly
# as it installs the region, and this reads it back. It is how one image can
# be asked for the run that is meant to fail, so the failure path can be
# proved without a second vessel and without losing the evidence the ordinary
# run already banks.
.global anomalous_vessel_mode
.type anomalous_vessel_mode, @function
anomalous_vessel_mode:
    movq anomalous_ny_vessel_mode(%rip), %rax
    retq
.size anomalous_vessel_mode, . - anomalous_vessel_mode

# void __ny_host_fail(const char *message)
#
# The shipped runtime defines this as a weak no-op, and `nyrt_fail` spins
# forever once it returns. In a vessel that means a user task looping with no
# rite ever submitted: it does not fault, does not exit, and says nothing, so
# the dispatcher sees nothing at all and only a timeout would notice. This
# strong definition replaces it, so a Ny failure leaves by the same door as a
# success -- the message is spoken as a console_write, and the task exits with
# a status that says Ny failed rather than a value Ny chose.
#
# The message belongs to the runtime. It is read-only here and arrives with a
# trailing newline the console does not admit, so it is copied into the
# vessel's own cell and trimmed there rather than edited where it lies.
#
# This function never returns, so the System V callee-saved contract has no
# observer: the saves below are what keeps the stack aligned for the calls,
# and the matching restores would be unreachable.
.global __ny_host_fail
.type __ny_host_fail, @function
__ny_host_fail:
    pushq %rbx
    pushq %r12
    pushq %rax

    testq %rdi, %rdi
    jz .Lvessel_fail_unspoken
    movq %rdi, %r12
    callq nyrt_str_length
    testq %rax, %rax
    jz .Lvessel_fail_unspoken
    cmpq $vessel_input_text_capacity, %rax
    jbe .Lvessel_fail_bounded
    movq $vessel_input_text_capacity, %rax
.Lvessel_fail_bounded:
    movq %rax, %rbx
    leaq anomalous_ny_vessel_line(%rip), %rdi
    movq %r12, %rsi
    movq %rbx, %rdx
    callq nyrt_mem_copy

    # Trim the runtime's framing. The console admits printable bytes only, and
    # a message that is nothing but framing is one the vessel cannot speak.
    leaq anomalous_ny_vessel_line(%rip), %rax
    movq %rbx, %rcx
.Lvessel_fail_trim:
    testq %rcx, %rcx
    jz .Lvessel_fail_unspoken
    cmpb $0x20, -1(%rax, %rcx)
    ja .Lvessel_fail_trimmed
    decq %rcx
    jmp .Lvessel_fail_trim
.Lvessel_fail_trimmed:
    movb $0, (%rax, %rcx)
    movq %rcx, anomalous_ny_vessel_line_length(%rip)
    leaq anomalous_ny_vessel_line(%rip), %rdi
    callq anomalous_rite_console_write
    movq $vessel_failure_status, anomalous_ny_vessel_status(%rip)
    jmp .Lvessel_exit
.Lvessel_fail_unspoken:
    movq $vessel_silent_failure_status, anomalous_ny_vessel_status(%rip)
    jmp .Lvessel_exit
.size __ny_host_fail, . - __ny_host_fail

.section .text.ny_vessel_entry,"ax",@progbits
.p2align 4
.global anomalous_ny_vessel_entry
.type anomalous_ny_vessel_entry, @function
anomalous_ny_vessel_entry:
    cld
    # The kernel enters on a 16-byte boundary; keep it so every System V
    # callee below observes the ordinary 8-byte entry offset.
    movq %rsp, %rax
    andl $15, %eax
    jnz .Lvessel_invalid

    # Install the region the vessel allocates from. The region is the host's:
    # Ny receives no address and cannot name it.
    movabsq $vessel_arena_address, %rdi
    movq $vessel_arena_size, %rsi
    callq nyrt_heap_init

    # Runtime ABI check, context begin, globals, Ny main, context end. Ny
    # issues its own console rites from inside this call.
    callq __ny_entry
    # Ny returns i64; this vessel's exit status is its low 32 bits.
    movl %eax, %eax
    movq %rax, anomalous_ny_vessel_status(%rip)

.Lvessel_exit:
    movabsq $vessel_mailbox_address, %r15
    movq anomalous_ny_vessel_status(%rip), %rax
    movl %eax, rite_payload(%r15)
    movl $0, rite_payload + 4(%r15)
    movw $rite_call_size, rite_call_header_size(%r15)
    movw $rite_operation_task_exit, rite_call_operation(%r15)
    movw $rite_payload_exit_status, rite_call_payload_kind(%r15)
    movw $0, rite_call_reserved(%r15)
    movq $rite_right_task_exit, rite_call_rights_present(%r15)
    movl $8, rite_call_payload_size(%r15)
    movl $8, rite_call_payload_limit(%r15)
    movabsq $vessel_exit_trace, %rax
    movq %rax, rite_call_trace_id(%r15)
    movq %rax, rite_call_trace_id + 8(%r15)
    vessel_submit
# Exit commits terminally: the kernel consumes the saved continuation and no
# reply is observable, so this address must never execute.
.global anomalous_ny_vessel_exit_return
anomalous_ny_vessel_exit_return:
.Lvessel_invalid:
.global anomalous_ny_vessel_failed
anomalous_ny_vessel_failed:
    ud2
.size anomalous_ny_vessel_entry, . - anomalous_ny_vessel_entry

# The door the host enters in a second task, while the vessel is parked at its
# yield. It is this same image: a second task makes its point by running at
# all, in its own address space and through its own mailbox, not by running
# something the vessel does not already contain. So it borrows the console
# stub and the entry's exit submission, and the only thing it adds is a
# message of its own and a status nothing else uses.
.global anomalous_ny_vessel_peer_entry
.type anomalous_ny_vessel_peer_entry, @function
anomalous_ny_vessel_peer_entry:
    cld
    movq %rsp, %rax
    andl $15, %eax
    jnz .Lvessel_invalid
    leaq anomalous_ny_vessel_peer_message(%rip), %rdi
    callq anomalous_rite_console_write
    movq $vessel_peer_status, anomalous_ny_vessel_status(%rip)
    jmp .Lvessel_exit
.size anomalous_ny_vessel_peer_entry, . - anomalous_ny_vessel_peer_entry

.section .rodata.ny_vessel_peer,"a",@progbits
.p2align 4
anomalous_ny_vessel_peer_message:
    .asciz "a peer task spoke while ny waited"

# The vessel's own writable state. Nothing survives a submission in a
# register, so the committed length and the exit status cross in memory.
.section .bss.ny_vessel_state,"aw",@nobits
.p2align 3
.global anomalous_ny_vessel_status
anomalous_ny_vessel_status:
    .zero 8
.global anomalous_ny_vessel_length
anomalous_ny_vessel_length:
    .zero 8
# The display stub's two derived sizes. They live here rather than in registers
# because vessel_submit clears every register before the gate, so anything the
# return path needs must survive outside them -- the same reason the console
# stub keeps its committed length in a cell.
.global anomalous_ny_vessel_row_bytes
anomalous_ny_vessel_row_bytes:
    .zero 8
.global anomalous_ny_vessel_body_length
anomalous_ny_vessel_body_length:
    .zero 8
.global anomalous_ny_vessel_line_length
anomalous_ny_vessel_line_length:
    .zero 8
# The delivered line, and room for the terminator the delivery does not carry.
# It is the vessel's own storage rather than the mailbox, so what Ny holds
# stays valid after the mailbox is answered again.
.global anomalous_ny_vessel_line
anomalous_ny_vessel_line:
    .zero vessel_input_text_capacity + 1
# How many times the vessel has yielded. Ny checks it, so a yield that did
# not complete is a value Ny can refuse rather than a silence.
.p2align 3
.global anomalous_ny_vessel_yields
anomalous_ny_vessel_yields:
    .zero 8
# The run the host asked for. The host writes it; the vessel only reads it.
.p2align 3
.global anomalous_ny_vessel_mode
anomalous_ny_vessel_mode:
    .zero 8
# The port this vessel declared. A reference, not a capability: every use of it
# is checked against the vessel's circle, so it confers nothing on its own. A
# zero generation means it has no port, which is also what a refused
# declaration leaves behind.
.p2align 3
.global anomalous_ny_vessel_port_slot
anomalous_ny_vessel_port_slot:
    .zero 8
.global anomalous_ny_vessel_port_generation
anomalous_ny_vessel_port_generation:
    .zero 8

.Llink_sequence:
    .zero 8
.Llink_text:
    .zero link_text_capacity + 1

.section .note.GNU-stack,"",@progbits
