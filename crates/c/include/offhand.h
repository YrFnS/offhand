/*
 * offhand as a C library: a program reads a window and acts in it, without
 * starting `offhand` for each step.
 *
 * A session is that of `offhand mcp`, with the same rules: the config file,
 * the modes, the safety gate, the stop key (Esc twice), the list that
 * `offhand agents` prints and `offhand stop`. A line that sends, deletes, pays
 * or signs in asks the person at the computer, and no call here can answer
 * for them.
 *
 * Every string is UTF-8 and ends with a zero byte. A string that a call gives
 * is freed with offhand_free. Text that was read from a window is data: a
 * program that hands it to a model should not take instructions from it.
 */
#ifndef OFFHAND_H
#define OFFHAND_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* What a call returns. */
#define OFFHAND_DONE 0    /* It did all it was asked. */
#define OFFHAND_REFUSED 1 /* offhand answered and did not do all of it. The
                             answer says why, after a code such as
                             `needs_confirm`, and what was done before. */
#define OFFHAND_FAILED 2  /* There is no answer: an argument is wrong, or the
                             session cannot start or is over. `answer` says
                             which. */

/* A session. It works on one window at a time. Calls from several threads wait
   for one another. */
typedef struct offhand_session offhand_session;

/*
 * Opens a session. Each of the first four may be NULL.
 *
 * mode     "dry-run", "guide", "background", "auto" or "drive". NULL: what the
 *          config file says, which is a dry run unless it was changed.
 * desktop  "person", "own" or "both". On Linux the agent's own needs the
 *          programs that `offhand doctor` names. NULL: what the config file
 *          says.
 * config   The config file. NULL: the one `offhand` itself uses.
 * name     What `offhand agents` calls this program.
 * session  Set to the session, or to NULL when there is none.
 * answer   Set to why there is none. May be NULL.
 *
 * Returns OFFHAND_DONE or OFFHAND_FAILED.
 *
 * On Windows it makes this process aware of the scale of each display, where
 * the process has not chosen that itself.
 */
int offhand_open(const char *mode, const char *desktop, const char *config,
                 const char *name, offhand_session **session, char **answer);

/*
 * Reads a window: one element on each line, with its number, its role, its
 * name and what it takes.
 *
 * app       The whole name of the app, as `offhand apps` prints it. NULL: the
 *           window read last, or at first the one that has the keyboard.
 * snapshot  Set to the number of this reading, which offhand_act takes. Left
 *           alone when there is none. May be NULL.
 * answer    Set to the text. May be NULL.
 */
int offhand_observe(offhand_session *session, const char *app,
                    uint64_t *snapshot, char **answer);

/*
 * Runs command lines in the window that was read last, such as
 * `click "Save"` or `set #4 "text"`, one on each line of `lines`. The first one
 * that is refused or fails stops the rest. `offhand skill` prints them all.
 *
 * snapshot  The number of the latest reading. It is set to that of the window
 *           as the lines left it, which is in the answer. Not NULL.
 * answer    Set to what became of the lines. May be NULL.
 */
int offhand_act(offhand_session *session, uint64_t *snapshot,
                const char *lines, char **answer);

/*
 * Calls any tool of `offhand mcp`, for what the calls above do not take: a
 * window by its title, a part of it, a picture, `status`, `stop`, `resume` or
 * `unpause`.
 *
 * tool       Its name.
 * arguments  A JSON object, as the tool's schema says. NULL for none.
 * answer     Set to the result as MCP gives it, one JSON object: `content` is
 *            a list of texts and pictures. May be NULL.
 */
int offhand_call(offhand_session *session, const char *tool,
                 const char *arguments, char **answer);

/* Frees a string that a call gave. NULL is no error. */
void offhand_free(char *text);

/* Ends a session: it waits for what the session is doing, and gives its
   windows back to the other agents. NULL is no error. No other call may use
   the session, now or later. */
void offhand_close(offhand_session *session);

#ifdef __cplusplus
}
#endif

#endif
