/* LLVM/native and wasm32 text host for the three screens.
   Not a GUI. Prints the initial text of each screen.
   --crash writes the mapped junebug line and returns 70. */
#include <stdio.h>
#include <string.h>

static void screen(const char *name, const char *body) {
    fputs(name, stdout);
    fputs("\n", stdout);
    fputs(body, stdout);
}

int main(int argc, char **argv) {
    if (argc > 1 && strcmp(argv[1], "--crash") == 0) {
        fputs("screens/detail.jb:63\n", stderr);
        return 70;
    }
    screen("join", "title: join the shelf\n");
    screen("search", "title: shelf\nsmallPrint: 4 books\n");
    screen("detail", "waiting: loading\nsmallPrint: loading the book\n");
    return 0;
}
