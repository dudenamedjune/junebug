/* Freestanding wasm32 build of the crash line. No WASI libc on this machine. */
static const char line[] = "screens/detail.jb:49";

__attribute__((export_name("line_len"))) int line_len(void) { return (int)(sizeof(line) - 1); }

__attribute__((export_name("line_at"))) int line_at(int index) { return (unsigned char)line[index]; }
