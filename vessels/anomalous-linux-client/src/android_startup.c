// Freestanding Android NDK entry for the bounded Linux application proof.
// The assembler captures the original RSP before calling this function.
// Neither Bionic startup nor its dynamic linker is part of this profile.
#include <elf.h>
#include <errno.h>
#include <stdint.h>

#if !defined(__ANDROID__) || __ANDROID_API__ != 35 || !defined(__x86_64__) || !defined(__LP64__)
#error "this fixture requires x86-64 Android API 35"
#endif

_Static_assert(sizeof(uintptr_t) == 8 && sizeof(long) == 8, "LP64 required");
_Static_assert(sizeof(Elf64_auxv_t) == 16, "unexpected Android auxiliary vector");

extern long anomalous_linux_client_syscall3(long number, unsigned long a, unsigned long b,
                                            unsigned long c);
extern _Noreturn void anomalous_linux_client_run(const uintptr_t *stack, long probe);

static int matches(const unsigned char *actual, const unsigned char *expected, unsigned count) {
    for (unsigned i = 0; i < count; ++i) {
        if (actual[i] != expected[i]) {
            return 0;
        }
    }
    return 1;
}

_Noreturn void anomalous_android_ndk_start(const uintptr_t *stack) {
    // Retain one ordinary read-only blob, without mergeable string sections.
    static const unsigned char arguments[] = "anomalous-editor\0normal\0fault";
    enum { program_size = sizeof("anomalous-editor"), normal_size = sizeof("normal") };
    // This fixture supplies the last 256 bytes of the initial stack. Verify
    // the in-block pointers before following either argument, including NUL.
    const unsigned char *base = (const unsigned char *)stack;
    if (((uintptr_t)base & 15) != 0 || stack[0] != 2 ||
        stack[1] != (uintptr_t)(base + 128) || stack[2] != (uintptr_t)(base + 160) ||
        stack[3] != 0 || stack[4] != 0 ||
        !matches(base + 128, arguments, program_size) ||
        !(matches(base + 160, arguments + program_size, normal_size) ||
          matches(base + 160, arguments + program_size + normal_size, sizeof("fault")))) {
        __builtin_trap();
    }
    if (stack[5] != AT_PAGESZ || stack[6] != 4096 ||
        stack[7] != AT_ENTRY || stack[8] != 0x400000 ||
        stack[9] != AT_NULL || stack[10] != 0) {
        __builtin_trap();
    }
    // The NDK-assembled SysV wrapper executes SYSCALL. The second unsupported
    // call in the editor independently exercises the saved GPR and red zone.
    long probe = anomalous_linux_client_syscall3(-1, 0, 0, 0);
    if (probe != -ENOSYS) {
        __builtin_trap();
    }
    anomalous_linux_client_run(stack, probe);
}
