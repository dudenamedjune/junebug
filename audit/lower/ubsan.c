/* Demonstrate LLVM/C signed-overflow UB that a naive lowering would hit.
   Build: clang -fsanitize=undefined -fno-sanitize-recover=undefined -O1 ubsan.c -o ubsan
   Run:   ./ubsan d | m | a | n
   d: INT64_MIN / -1   (sdiv)
   m: INT64_MIN % -1   (srem)
   a: INT64_MAX + 1    (add nsw)
   n: -INT64_MIN       (sub nsw)
   The sanitizer is the result. A wrapped print would be the UB manifesting, not a spec answer.
*/
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv) {
    volatile int64_t minv = INT64_MIN;
    volatile int64_t mone = -1;
    volatile int64_t maxv = INT64_MAX;
    volatile int64_t one = 1;
    int which = (argc > 1 && argv[1][0]) ? argv[1][0] : '?';
    int64_t r = 0;
    if (which == 'd') r = minv / mone;
    else if (which == 'm') r = minv % mone;
    else if (which == 'a') r = maxv + one;
    else if (which == 'n') r = -minv;
    else {
        fprintf(stderr, "usage: ubsan d|m|a|n\n");
        return 2;
    }
    printf("%lld\n", (long long)r);
    return 0;
}
