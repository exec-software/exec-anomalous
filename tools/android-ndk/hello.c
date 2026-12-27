#include <unistd.h>

int main(void) {
    static const char bytes[] = "Android on Anomalous\n";
    return write(STDOUT_FILENO, bytes, sizeof bytes - 1) == sizeof bytes - 1 ? 0 : 1;
}
