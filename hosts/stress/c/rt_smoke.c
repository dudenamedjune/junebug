/* Call the C runtime shutdown path with an empty arena, repeatedly. */
#include <stdint.h>
#include <stdio.h>

void jb_rt_shutdown(void);
int32_t jb_halt_code_get(void);
int32_t jb_fail_len(void);

int main(void) {
  int i;
  for (i = 0; i < 2000; i++) {
    if (jb_halt_code_get() != 0) {
      fprintf(stderr, "rt smoke halt code\n");
      return 2;
    }
    if (jb_fail_len() != 0) {
      fprintf(stderr, "rt smoke fail len\n");
      return 3;
    }
    jb_rt_shutdown();
  }
  printf("rt_smoke loops=2000\n");
  return 0;
}
