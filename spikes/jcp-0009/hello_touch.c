#include <stdio.h>
extern unsigned char jb_crypto_touch(void);
int main(void) {
    unsigned char x = jb_crypto_touch();
    printf("hello %u\n", (unsigned)x);
    return 0;
}
