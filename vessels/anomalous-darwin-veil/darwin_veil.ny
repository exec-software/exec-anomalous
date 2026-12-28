module anomalous_darwin_veil

# Darwin call policy, in the veil rather than the kernel (ADR 0053). The
# kernel reads the Mach-O and holds no table of foreign calls; what a Darwin
# selector means, and what answer it deserves, is decided here.
#
# Nothing in this module knows the rite ABI. It sees a host that will fill a
# buffer with one sealed invocation and a host that will carry one answer
# back. That is deliberate: the ABI is ours and unstable, so what the
# toolchain supplies is the ability to reach it, not bindings to it.

# The host writes one sealed invocation into a buffer this module owns and
# answers how many bytes it wrote. A ptr<u8> argument is what NIL-0040 added;
# before it a Ny veil could not be handed bytes at all.
@interop("host")
fn anomalous_darwin_request(record: ptr<u8>, capacity: i64) -> i64
end fn

# One answer for one invocation. `carry` is the Darwin failure signal: a BSD
# call reports failure by setting the carry flag and returning a positive
# errno, not by returning a negative value the way Linux does (ADR 0242).
@interop("host")
fn anomalous_darwin_complete(value: i64, secondary: i64, carry: i64) -> i64
end fn

# A call this policy will not answer. Retiring is not an error reply: the
# caller is withdrawn rather than told a lie about a call we do not implement.
@interop("host")
fn anomalous_darwin_retire(reason: i64) -> i64
end fn

# A selector is one 64-bit word and six arguments follow it, little-endian.
let record_bytes: i64 = 56

# The call class lives in the top byte of the selector's low 32 bits. This is
# an x86-64 encoding only: an arm64 Darwin caller passes the bare BSD number
# with no class at all, so nothing here transfers to arm64 unchanged.
let class_shift: i64 = 24
let number_mask: i64 = 16777215

let class_mach: i64 = 1
let class_unix: i64 = 2
let class_machdep: i64 = 3
let class_diagnostic: i64 = 4

# BSD numbers, checked against the published syscalls.master rather than
# recalled. Entry 71 is also spelled mmap there but is the retired 4.3BSD
# call that resolves to nosys; 197 is the live one.
let unix_exit: i64 = 1
let unix_write: i64 = 4

# POSIX mandates 9 for EBADF on every Unix, so it needs no Darwin-specific
# check. Any errno that is not identical across Unixes must be verified
# against Apple's own table before it appears here.
let errno_bad_file: i64 = 9

let standard_output: i64 = 1

# Outcomes this policy can reach, distinct so a host can report which.
let outcome_served: i64 = 0
let outcome_refused: i64 = 1
let outcome_retired: i64 = 2
let outcome_malformed: i64 = 3

fn trap_class(selector: i64) -> i64
    return (selector >> class_shift) & 255
end fn

fn trap_number(selector: i64) -> i64
    return selector & number_mask
end fn

# Read one little-endian 64-bit word out of the sealed record.
fn record_word(record: ptr<u8>, offset: i64) -> i64
    let mut value: i64 = 0
    let mut index: i64 = 7
    while index >= 0 do
        value = (value << 8) | (record[offset + index] as i64)
        index = index - 1
    end while
    return value
end fn

# What this policy does with one invocation. Pure: it reads the record and
# answers an outcome, so what the veil decides can be checked without a host.
fn decide(selector: i64, first: i64, second: i64, third: i64) -> i64
    # A selector with anything above its low 32 bits set is not a Darwin call.
    # The caller left something in RAX that no class defines.
    if (selector >> 32) != 0 then
        return outcome_malformed
    end if
    let number: i64 = trap_number(selector)
    if number == 0 then
        return outcome_malformed
    end if
    let call_class: i64 = trap_class(selector)
    # An undefined class is malformed, not merely unimplemented. Class zero is
    # the case that matters: it is what a bare Linux syscall number looks like
    # arriving here, since on x86-64 the class byte is the only thing that
    # distinguishes the two. Reporting that as "retired" would hide a
    # misrouted caller behind the same answer as a Mach trap we decline to
    # serve, and those need different diagnoses.
    if call_class < class_mach then
        return outcome_malformed
    end if
    if call_class > class_diagnostic then
        return outcome_malformed
    end if
    # A Mach trap bottoms out in mach_msg and means MIG remote procedure
    # calls, not a call table. This policy does not pretend to serve one.
    if call_class == class_mach then
        return outcome_retired
    end if
    # machdep and diagnostic are defined classes this policy does not serve.
    if call_class != class_unix then
        return outcome_retired
    end if
    if number == unix_write then
        # Only standard output, only a real buffer, only a bounded count.
        if first != standard_output then
            return outcome_refused
        end if
        if second == 0 then
            return outcome_refused
        end if
        if third <= 0 then
            return outcome_refused
        end if
        if third > 4096 then
            return outcome_refused
        end if
        return outcome_served
    end if
    if number == unix_exit then
        return outcome_served
    end if
    return outcome_retired
end fn

fn main() -> i64
    let record = allocate<u8>(record_bytes)
    let delivered: i64 = anomalous_darwin_request(record, record_bytes)
    if delivered != record_bytes then
        deallocate(record)
        return 91
    end if
    let selector: i64 = record_word(record, 0)
    let first: i64 = record_word(record, 8)
    let second: i64 = record_word(record, 16)
    let third: i64 = record_word(record, 24)
    deallocate(record)

    let outcome: i64 = decide(selector, first, second, third)
    if outcome == outcome_served then
        # A served write answers the count it accepted, with carry clear.
        if trap_number(selector) == unix_write then
            let crossed: i64 = anomalous_darwin_complete(third, 0, 0)
            if crossed != 1 then
                return 92
            end if
            return 42
        end if
        let left: i64 = anomalous_darwin_complete(0, 0, 0)
        if left != 1 then
            return 93
        end if
        return 43
    end if
    if outcome == outcome_refused then
        # Darwin's failure: carry set and a positive errno in the return
        # register. Not a negative value.
        let reported: i64 = anomalous_darwin_complete(errno_bad_file, 0, 1)
        if reported != 1 then
            return 94
        end if
        return 44
    end if
    let withdrawn: i64 = anomalous_darwin_retire(outcome)
    if withdrawn != 1 then
        return 95
    end if
    return 45
end fn
