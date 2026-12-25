/*
 * Reads the window of an app, then runs a line in it:
 *
 *   save "Text Editor" 'click "Save"'
 *
 * With no line it only reads. On Linux, from the folder of the repository:
 *
 *   cargo build --release -p offhand-c
 *   cc -Icrates/c/include crates/c/examples/save.c \
 *      -Ltarget/release -loffhand_c -Wl,-rpath,"$PWD/target/release" -o save
 */
#include <offhand.h>
#include <stdio.h>

/* Prints what a call answered, and frees it. */
static void say(char *answer)
{
    if (answer != NULL)
        printf("%s\n", answer);
    offhand_free(answer);
}

int main(int argc, char **argv)
{
    offhand_session *session;
    uint64_t snapshot = 0;
    char *answer;
    int result;

    if (argc < 2 || argc > 3) {
        fprintf(stderr, "usage: %s APP [LINE]\n", argv[0]);
        return 2;
    }
    /* Background mode: the person keeps their mouse and keyboard. */
    result = offhand_open("background", "person", NULL, "save example",
                          &session, &answer);
    if (result != OFFHAND_DONE) {
        say(answer);
        return 1;
    }
    result = offhand_observe(session, argv[1], &snapshot, &answer);
    say(answer);
    if (result == OFFHAND_DONE && argc == 3) {
        result = offhand_act(session, &snapshot, argv[2], &answer);
        say(answer);
    }
    offhand_close(session);
    return result == OFFHAND_DONE ? 0 : 1;
}
