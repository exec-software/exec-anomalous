// The foreign compiler is part of this test. No CRT, Windows headers or DLLs.
typedef unsigned long dword;
typedef void *handle;
__declspec(dllimport) handle GetStdHandle(dword selector);
__declspec(dllimport) int WriteFile(handle file, const void *data, dword length,
                                    dword *written, void *overlapped);

_Static_assert(sizeof(dword) == 4 && sizeof(handle) == 8, "Windows LLP64 required");

dword windows_entry(void) {
    static const char message[] = "ny saw the rite succeed";
    const dword size = sizeof(message) - 1;
    dword count = 0xffffffff;
    handle output = GetStdHandle((dword)-11);
    if (!output || output == (handle)-1)
        return 1;

#ifdef windows_refusals
    // This profile exposes stdout only. Refusals leave no console record.
    // Flip just a high handle bit to catch a DWORD-sized comparison.
    handle wrong = (handle)((unsigned long long)output ^ (1ull << 32));
    if (WriteFile(wrong, message, size, &count, 0) || count)
        return 2;
    count = 0xffffffff;
    if (WriteFile(output, message, size, &count, &count) || count)
        return 2;
    if (WriteFile(output, message, size, 0, 0))
        return 2;
    count = 0xffffffff;
    if (WriteFile(output, message, size - 1, &count, 0) || count)
        return 2;
    count = 0xffffffff;
    if (WriteFile(output, message + 1, size, &count, 0) || count)
        return 2;
#endif
    if (!WriteFile(output, message, size, &count, 0) || count != size)
        return 3;
    return count;
}
