/* Process entry. The LLVM text defines jb_entry, not main.
 * wasi-sdk rewrites an LLVM `main` into a symbol the command crt does not call.
 */
int jb_entry(void);

int main(void) { return jb_entry(); }
