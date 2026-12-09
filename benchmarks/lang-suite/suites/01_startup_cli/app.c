#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char** argv) {
    const char* a1 = (argc > 1) ? argv[1] : "";
    const char* a2 = (argc > 2) ? argv[2] : "0";
    long long v = strtoll(a2, NULL, 10) + (long long)strlen(a1) + (long long)argc;
    printf("BENCH sum=%lld\n", v);
    return 0;
}
