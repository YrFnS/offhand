//! What `offhand help` prints, and the part of it that is about one command.

/// The paragraphs under the options, by how each starts, and the commands
/// it is about.
const PARAGRAPHS: [(&str, &[&str]); 5] = [
    ("agents prints", &["agents", "stop"]),
    ("allow puts", &["allow"]),
    ("apps prints", &["apps", "displays"]),
    (
        "windows, apps,",
        &[
            "windows",
            "apps",
            "displays",
            "observe",
            "screenshot",
            "bench",
            "mcp",
            "run",
            "act",
        ],
    ),
    ("doctor changes", &["doctor"]),
];

/// What `offhand <command> --help` prints: the usage of `command`, its
/// options and what `HELP` says of it further down. All of `HELP` for a
/// word that is no command with a usage.
pub fn of(command: &str) -> String {
    let mut parts = HELP.trim_end().split("\n\n").skip(1);
    let usage = parts.next().unwrap_or_default();
    let named = format!("  offhand {command} ");
    let mut own = false;
    let usage: Vec<&str> = usage
        .lines()
        .filter(|line| {
            // A line that goes on with the one above stands further right.
            if line.starts_with("  offhand ") {
                own = line.starts_with(&named);
            }
            own
        })
        .collect();
    if matches!(command, "help" | "version") || usage.is_empty() {
        return HELP.to_owned();
    }
    let options = format!("Options for {command}:");
    let mut shown = format!("Usage:\n{}\n", usage.join("\n"));
    for part in parts {
        let about = if part.starts_with("Options for every command:") {
            // Their usage says which options they take.
            !matches!(command, "replay" | "skill")
        } else {
            part.starts_with(&options)
                || PARAGRAPHS
                    .iter()
                    .any(|(start, of)| part.starts_with(start) && of.contains(&command))
        };
        if about {
            shown = format!("{shown}\n{part}\n");
        }
    }
    shown + "\n`offhand help` prints the help of every command.\n"
}

pub const HELP: &str = "\
offhand: let an AI agent use your computer while you keep using it

Usage:
  offhand setup [options]           Say what works on this computer and add offhand to the
                                    settings of your agents, each after your yes. offhand
                                    alone does this too until one of them has it
  offhand agents [options]          List the agents at work on this computer
  offhand stop [options] <number>   Stop one of them, by its number in that list, for good.
                                    `stop --all` stops every one. With --id, from
                                    `agents --json`, only while the number is that agent's
  offhand allow [options]           Ask you now whether agents may press Send in one window
                                    for a time you give, so that you can leave. Windows only
  offhand apps [options]            List the running apps that have a window
  offhand displays [options]        List the displays
  offhand windows [options]         List the open windows: handle, app, title
  offhand observe [options]         Print the elements of one window
  offhand screenshot [options]      Save a picture of one window or one display as a PNG
                                    file, and print where its pixels are on screen
  offhand act [options] [LINE]...   Run command lines, one command per LINE
  offhand run [options] TASK        Work on TASK in one window with offhand's own loop:
                                    look, ask a model, run the lines it answers with
  offhand models [options]          Ask the endpoint the config names for its models, and its
                                    model for one word: is the name right, the key, the speed
  offhand history [options]         List the tasks of run that ended, oldest first, while
                                    run.history in the config is on. `history --delete`
                                    deletes the list
  offhand key [options] TASK [HOST] Keep the key of a model service in the system's key
                                    store: `key set openai` asks for it and shows none of
                                    it, `key remove openai` removes it
  offhand replay [options] FILE     Print how long each step of each run in FILE took, a
                                    log run writes while timing.log is on, and the tokens
                                    of a step that was counted. It reads FILE alone and
                                    acts on nothing; --json is its one option
  offhand mcp [options]             Serve observe, act, status, stop, resume and unpause
                                    to an agent as MCP tools, on standard input and output
  offhand bench [options]           Time how long one window takes to list, read and
                                    capture, and print the size of its snapshot
  offhand doctor [options]          Check that offhand can work on this computer, and
                                    say what to do about each thing that is wrong
  offhand skill                     Print the skill file that teaches an agent to use
                                    offhand, as Markdown. It takes no option
  offhand help                      Show this text. --help after a command shows its part
  offhand version                   Show the version

Options for every command:
  --config <path>                    Use this config file
  --json                             Print one JSON object instead of text (not for mcp and setup)
                                     Its `ok` is true exactly when the command ends with 0. One
                                     that ends with 1 and has something to show keeps it in `data`

Options for setup:
  --mode <name>                      The mode an agent starts offhand in, as for mcp
                                     (default: background)
                                     It looks for the settings of Claude Code, Codex, Cursor
                                     and OpenCode that are yours for every project, shows the
                                     lines it would add to each, and adds them only when you
                                     type yes at a terminal. A --config given with it goes into
                                     the entry

Options for allow:
  --app, --title, --window           Choose the window as for observe. One is needed
  --minutes <n>                      How long the yes lasts, from 1 to 480. Always needed

Options for observe:
  --window <handle>                  Read the window with this handle
  --app <name>                       Read the window of this app: its whole name, any case
  --title <text>                     Read the window whose title contains this text, any case
                                     Give at most one of the three. With none, observe
                                     reads the window that has the keyboard
                                     The first line it prints is `snapshot` and a mark
                                     of what it read, which act --snapshot takes
  --interactive                      Print only the elements that accept a command
  --surfaces                         Print only what is in an open menu, dialog or popover. The
                                     line `open in it:` names each of those, also without this
  --within <#id>                     Print only this element and what is inside it
  --from <n>                         With --within: print its whole text from character n on, 0 first
  --text <text>                      Print only the elements whose name or value contains this text
  --role <word>                      Print only the elements with this role, such as button or field
  --screenshot <file.png>            Also write a picture of the window to this file, in place
                                     of any file of that name, and print `image`, `screen`
                                     and `scale` under the elements, as screenshot does. When
                                     no picture is written, the last line starts `no picture`
                                     (`no_picture` in JSON) and the command ends with 1
  --numbers                          With --screenshot: draw on the picture the `#id` of each
                                     printed element that takes a command, beside a frame of
                                     its colour. A last line (`numbers` in JSON) says of how
                                     many

Options for screenshot:
  --out <file.png>                   Write the picture to this file, in place of any file
                                     of that name. Always needed
  --window, --app, --title           Choose the window as for observe. With none of them and
                                     no --display, the window that has the keyboard
  --display <number>                 Capture a whole display in place of a window: 1 is the
                                     main display, the others follow from left to right
                                     A number holds until a display is added, removed or
                                     moved: run `offhand displays` again after that
                                     A picture whose longer side has more pixels than
                                     screenshot.side_pixels in the config (1568 unless set)
                                     is scaled down. Under the window or display it prints
                                     `image`, the picture's size in pixels; `screen`, the
                                     place it shows, in screen points; and `scale`, the
                                     points one pixel covers, across and down. The pixel x,y
                                     of the picture starts at the screen point
                                     screen x + x * scale, screen y + y * scale

Options for bench:
  --window, --app, --title           Choose the window as for observe. With none of them,
                                     the window that has the keyboard
  --runs <count>                     Measure each step this many times (default: bench.runs
                                     in the config, 5 unless set)
                                     It prints the fastest, the median and the slowest time
                                     of each step, in milliseconds: `windows` lists the open
                                     windows, `snapshot` reads the window's elements, `text`
                                     builds the text observe prints, `element` reads one
                                     element again as is done just before an action, and
                                     `capture` takes the window's picture and keeps none.
                                     It acts on nothing and writes no file, but with --line
  --line <command>                   Also run this one line on the window in each run, in
                                     background mode, and time it as `line`: `click \"Save\"`.
                                     It names its element, acts as often as there are runs,
                                     and passes the safety gate each time: a risky one asks
                                     the person, whose answer is then in the time

Options for act:
  --mode <name>                      How to act: dry-run, background, auto, drive or guide
                                     (default: from the config, else dry-run).
                                     auto acts as background does where that can, and as drive
                                     does where background answers needs_drive, unless
                                     drive.allow in the config keeps real input off; the
                                     result says how each line ran. On the agent's own desktop
                                     it is background
                                     `window move X,Y`, `window resize WxH`, `window minimize`,
                                     `window maximize` and `window restore` run in drive and
                                     auto, and in background on the agent's own desktop;
                                     `window front` runs in drive and auto only
                                     `close \"App\"` asks every window of that app to close, by
                                     the name `offhand windows` lists them under, in the modes
                                     that run `open`. The person is asked first, unless a line
                                     of the same run opened the app, another looked in it and
                                     it has no newer window, or it is on the agent's own desktop
                                     `upload \"C:\\whole\\path.pdf\"` names one file in the open
                                     dialog that asks for one, as a web page's file button
                                     opens it, and confirms the dialog. The person is asked
                                     about every file, in every mode. On Linux it needs the
                                     agent's own desktop
                                     `clipboard get` prints the text on the clipboard,
                                     `clipboard set \"text\"` and `clipboard clear` change it for
                                     the lines of this run, in drive and auto, and then what
                                     was there is put back. Reading what no line of the run
                                     put there asks the person
                                     `hold shift`, `hold w` and `hold mouse #3` keep a key or
                                     a button down for the `click`, `move`, `drag`, `scroll`,
                                     `key` and `wait 500` lines after it, until `release` or
                                     the end of the run, in drive and auto only
                                     guide acts on nothing: `circle #5 \"Press this\" green`,
                                     `box`, `arrow`, `highlight` and `note #7 \"text\"` draw
                                     over the person's screen, and `clear` takes them away.
                                     They go when the command ends, so end it with `wait 5000`;
                                     `offhand mcp --mode guide` keeps them. Any line that acts
                                     is refused
  --stdin                            Read command lines from standard input
  --window, --app, --title           Choose the window as for observe. Every mode but dry-run
                                     needs one of them; a dry run reads no window
  --snapshot <mark>                  The mark observe printed for that window. Every mode but
                                     dry-run needs it: #ids are the ones that observe printed,
                                     and when the window's elements have changed since, no
                                     line runs and the answer is stale_ref: observe again
                                     A point, as in `move 640,400`, is a pixel of the picture
                                     the MCP server's observe returned. This command sends no
                                     picture, so background, auto and drive refuse a point here
                                     The command ends with 1 when a line stopped the batch
  --text <text>                      Print the elements whose name or value contains this text
                                     once the lines ran, or that none does. To see the whole
                                     window as the lines left it, run observe again
                                     A line may name its element in place of #id, as in
                                     `click \"Save\"` or `click button \"Save\"`: the name is
                                     looked up when the line runs, and one that fits none or
                                     several does nothing. A second element of a name that
                                     came since the window was read and is not on screen may
                                     go unseen. After a line that opens a dialog put
                                     `wait \"text\"`, with a text only the dialog has
  --desktop <person|own>             Where background and auto work (default: default_desktop
                                     in the config, else person): on the person's desktop, or
                                     on the agent's own, which their screen never shows. The
                                     agent's own is made for this run, empty, and ends with
                                     it, and so do the apps on it. So the first lines `open`
                                     an app, --app or --title names its window for the lines
                                     after them, and --window and --snapshot are refused. A
                                     line that names its element, or waits for a text, works
                                     in the window the last `open` before it brought.
                                     Nothing holds the keyboard there: `focus #N` names the
                                     text field that the `type` and `key` lines after it go
                                     to, and only while the watch window shows that desktop.
                                     Refused with --mode drive; a dry run takes no notice
  --no-watch                         Do not show the agent's own desktop to the person. A run
                                     there shows it for as long as it lasts, in a small watch
                                     window in a corner of their main display. That window
                                     is never the active one, lets every click through to
                                     what is under it, and is in no picture and no list of
                                     windows offhand gives. The [watch] table of the config
                                     sets it: show, corner, side_pixels, refresh_millis, on_top

Options for models:
  --json, --config <path>            As for every command: there is no other. It asks the
                                     endpoint of the [harness] table (name `openai-compatible`,
                                     `anthropic` or `vendor`) as run does, and sends nothing of
                                     the screen. It prints the models the endpoint lists, says
                                     when harness.model is not one of them, and how long its
                                     first word took to come. It ends with 1 when either question
                                     got no answer

Options for key:
  --json, --config <path>            As for every command: there is no other, and none takes
                                     the key itself. HOST is a service offhand knows
                                     (anthropic, gemini, groq, mistral, openai, openrouter)
                                     or a host, as in `key set api.example.com`; without it,
                                     that of the endpoint the config names. run and models
                                     take the key from there with harness.key_store = true,
                                     and send it to that host alone. The store is Credential
                                     Manager on Windows and the Secret Service on Linux

Options for run:
  --script <file>                    Take the model's replies from this file, one for each
                                     turn, with a line `---` between two: command lines, or
                                     the one line `done \"...\"` or `fail \"...\"`. Without
                                     it the model is what the [harness] table of the config
                                     names (name, model, base_url, key_env, key_file, key_store,
                                     efforts, reply_tokens, reply_millis, standby, session): a
                                     CLI harness, a program on this computer; with the name `anthropic`
                                     Anthropic's own API; with `openai-compatible` the HTTP
                                     endpoint at base_url; or with `vendor` a known service,
                                     which model names with its model, as in `openai:<model>`.
                                     The key is in the variable key_env names, one that begins
                                     with OFFHAND_, or for `vendor` in key_file, a file only you
                                     can open with lines `openai = <key>`, or in the system's
                                     key store with key_store (see key). The task and the
                                     window's text go to it. With none of them, run says no model
                                     is set up
  --mode, --desktop                  As for act. A dry run, the default, reads the window and
                                     judges every line of every reply, and does nothing
                                     A task that is one plain command runs at once with no model:
                                     scroll up, down, left or right; open or launch an app;
                                     press a key; click an element by its name; minimize,
                                     maximize or restore the window. It passes the checks of
                                     every line. run.plain_commands turns this off
  --window, --app, --title           The window the task is about: every mode but dry-run needs
                                     one on the person's desktop. On the agent's own, an
                                     `open` line of the model's brings it. The [run] table of
                                     the config bounds a task; 0 is for a task that was done
                                     With timing.log on, each step's times are appended to
                                     timing.file: no text of the screen, model or lines
                                     Where an endpoint's reply says what it cost in tokens,
                                     the log holds each step's and the run ends with the sum
  --json-lines                       Print one JSON object on each line as the run goes: the
                                     `event` in its `data` is `start`, then `step` for each
                                     step once it is over, then `end`, whose `ok` is as for
                                     --json, which prints one object at the end
                                     While a run goes on, a line typed in its terminal is a new
                                     task in place of the old one, from the next step on (the
                                     event `task`). Standard input that is no terminal, and on
                                     macOS any, is not read

Options for mcp:
  --mode <name>                      How the server's one session acts, for its whole life,
                                     as for act (default: from the config, else dry-run).
                                     status says whether auto may use real input. An observe
                                     that names another window goes to it and one that names
                                     the first goes back: limits.session_windows in the config
                                     bounds how many windows it has, and status lists them
  --desktop <person|own|both>        Where the session works, as for act. The agent's
                                     own desktop lasts as long as the server: act opens an
                                     app there with snapshot 0 and answers with its window.
                                     What background mode cannot do
                                     there is needs_drive, and drive mode does not go there.
                                     With both, the server has a session on each: the person's
                                     desktop in the server's mode, the agent's own in
                                     background mode. observe finds a window on either, or on
                                     the one its `desktop` names; act goes where its snapshot
                                     came from. The two are one agent: one stop, one count of
                                     lines. A dry run stays on the person's desktop alone
  --no-watch                         Do not show the agent's own desktop to the person, as
                                     for act. The watch window comes with the first open and
                                     lasts as long as the server: status says if it is there
  --read-only                        Serve observe and status only, the tools that change
                                     nothing; the session is a dry run. Refused with
                                     --mode background, --mode auto and --mode drive
  --http <port>                      Serve over HTTP at http://127.0.0.1:<port>/mcp in place
                                     of standard input and output: to this computer alone,
                                     and only to a client that sends the token in the file
                                     mcp.token_file names. offhand makes the token and says
                                     where it is. It is one session: when the client ends
                                     it, so does the server. 0 takes any free port
  --print-config                     Print the entry that starts this server, for Claude
                                     Code, Codex, Cursor and OpenCode, ready to paste into
                                     the harness's config file, and start no server. A
                                     --mode, --desktop, --no-watch, --config or --read-only
                                     given with it goes into the entry

agents prints one line for each session of mcp, run and act that can act (no dry run):
its number; the client's name; ready, working, paused or stopped; its mode and desktop;
the id of its process; and its windows, the one it works on now first: the others are
`other_windows` in JSON. In JSON `started` is in seconds since 1970, UTC.
A window one agent works is `claimed` by it, and refused to every other until that session
ends or the window closes. stop has the
force of the stop key: the session runs no further line, and nothing its agent does lifts
that. Each run of act is an agent of its own, so there a stop ends that run and no later
one. The list is in the folder agents.folder names, and all who share it see each other; a
session that cannot use it runs no line that acts. An agent of which only the number can be
read is `unknown`, and in JSON all else of it is null. When one cannot be stopped, stop
names it and ends with 1, and the others are stopped all the same. Of a config file with
an error in it both read agents.folder and say so. Of one that is no TOML they cannot, and
look in the default folder.

allow puts the question in a dialog on your screen, which only you can answer, and then
runs until the time is over: leave its terminal open. While it runs, no session of the same
offhand program asks before it presses a button that says only that it sends, in that window
and on the site it shows, also a session that starts later. Every other question still
comes, so paying and deleting wait for you. The yes ends with the time, Ctrl+C, the stop
key, `offhand stop` or the window. offhand does not see what is sent or to whom. With
safety.send_minutes = 0 in the config no yes lasts, this one neither.

apps prints one line for each running app that has a window: its name in quotes, which
is the name --app takes; `pid`, the id of its process; and `windows`, how many windows it
has. Two processes of one program are two lines. displays prints one line for each
display: the number --display takes; the place of its top left corner and its size, in
screen points; `scale`, how large things are drawn on it; and `primary` for the main one.

windows, apps, displays, observe, screenshot, bench, mcp, run and act in every mode but
dry-run read the screen, on Windows and, through an X server, on Linux; on macOS none does
yet. A dry run of act reads no screen anywhere: it shows what would happen and does nothing.

doctor changes nothing on the computer and reads no window. It prints one line
per check, each ok, problem or unknown, with what to do under each one that is
not ok, and ends with 1 when a check is a problem.
";
