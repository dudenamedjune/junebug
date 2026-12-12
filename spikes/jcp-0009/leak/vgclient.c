#include <stddef.h>
#include <valgrind/memcheck.h>

void jb_make_undefined(void *p, size_t n) {
    VALGRIND_MAKE_MEM_UNDEFINED(p, n);
}

void jb_make_defined(void *p, size_t n) {
    VALGRIND_MAKE_MEM_DEFINED(p, n);
}
