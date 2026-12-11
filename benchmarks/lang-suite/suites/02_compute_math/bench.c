#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

static int64_t count_primes(int64_t limit) {
    int64_t count = 0;
    for (int64_t n = 2; n <= limit; ++n) {
        int64_t is_p = 1;
        for (int64_t d = 2; d * d <= n; ++d) {
            if (n % d == 0) {
                is_p = 0;
                break;
            }
        }
        count += is_p;
    }
    return count;
}

static double matmul_trace(int64_t n) {
    int64_t size = n * n;
    double* a = (double*)malloc((size_t)size * sizeof(double));
    double* b = (double*)malloc((size_t)size * sizeof(double));
    double va = 0.01, vb = 0.02;
    for (int64_t idx = 0; idx < size; ++idx) {
        a[idx] = va;
        b[idx] = vb;
        va += 0.013;
        if (va > 0.97) va -= 0.97;
        vb += 0.017;
        if (vb > 0.89) vb -= 0.89;
    }
    double diag_sum = 0.0;
    for (int64_t i = 0; i < n; ++i) {
        double acc = 0.0;
        int64_t row_off = i * n;
        for (int64_t k = 0; k < n; ++k) {
            acc += a[row_off + k] * b[k * n + i];
        }
        diag_sum += acc;
    }
    free(a);
    free(b);
    return diag_sum;
}

int main(void) {
    int64_t primes = 0;
    double mat_acc = 0.0;
    for (int64_t round = 0; round < 24; ++round) {
        primes += count_primes(250000 + round);
        for (int64_t rep = 0; rep < 12; ++rep) {
            mat_acc += matmul_trace(160);
        }
    }
    int64_t check = primes + ((mat_acc > 1000.0) ? 1 : 0);
    printf("BENCH sum=%lld\n", (long long)check);
    return 0;
}
