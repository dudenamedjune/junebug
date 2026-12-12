/* One process, many jb_entry calls. LeakSanitizer runs once at exit. */
int jb_entry(void);

int main(void) {
  int i;
  for (i = 0; i < 100; i++) {
    int rc = jb_entry();
    if (rc != 0) {
      return rc;
    }
  }
  return 0;
}
