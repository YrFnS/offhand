# Limits

What offhand cannot do because of how it, Windows, Linux or an app works. None
of these is an open fault: those are in the
[issues](https://github.com/YrFnS/offhand/issues). What ran on each system is in
[`PLAN.md`](../PLAN.md#what-works).

## Who the safety rules hold

- The safety rules hold an agent that has only offhand's tools. A program that
  runs as the person can do on the screen what the person can, so no rule of
  offhand stops it.
- A window is checked right before an action, and Windows and X11 let it change
  between the check and the event. offhand checks before each event and lets go
  of what it holds, but the first moment cannot be closed.
- Input is watched while a batch acts and not between batches, by the privacy
  rule. In drive mode a person's input between two batches pauses nothing.
- A question shows the number of characters bound for a password or card field,
  and never the text.
- When `offhand run` ends as done, the model said so and the window read the
  same twice. It is no proof that the window shows the task done.
- Agents see each other only when they share one `agents.folder` and all have an
  offhand that keeps the list. `offhand act` holds its window for its one run.

## All systems

- A scroll can run and change nothing, because some controls ignore the wheel.
  The caller has to look.
- After a batch, offhand reads until two readings match, within
  `limits.wait_millis`. A change that comes later is seen by the next reading.
- A dialog that a web page draws inside itself is no window of the system, so
  typing is not stopped by it.
- `open` reads an address strictly. Text that looks like a path, and `file:` and
  `shell:` addresses, are refused before anybody is asked.
- A move or resize is refused, and never cut to fit, when less than 64 by 64
  points of the window would show or when it is larger than all displays
  together. Such a window has to be resized first.
- A window line drops the picture that points are counted from, even when the
  line is refused.
- How often and how far a picture is made smaller is fixed.
- `offhand screenshot --out` replaces a file of that name without asking.

## Windows

- Taking the keyboard focus brings a window forward, so on the person's desktop
  `focus`, `type` and `key` need drive mode.
- Windows sometimes leaves an app that has just started behind another window.
  Drive lines are refused until it is in front.
- Protected video comes out black in a picture, with no warning.
- A typed key waits in its app's queue, so offhand types the next once the app
  has answered often enough to have taken it, for 3 seconds at most. A dialog that
  the key opens is seen before the next key goes out. The rest of the line is not
  typed for an app that is busy for longer. An app that has many messages of its
  own waiting, and one run as administrator, can still be given a key too early.
- A page script that blocks for more than 200 ms can give an old answer, and an
  app slower than the double-click time sees two single clicks.
- A slider or list that a web page builds from other elements is offered `set`,
  because nothing tells it apart. The line then fails and says where to look.

### The agent's own desktop

- Windows refuses real input and a picture of the whole display there. offhand
  uses accessibility actions, posted messages and pictures of single windows.
- The clipboard is shared with the person's desktop.
- Typed text and keys go to a control that is a window itself, as those of Windows
  Forms and of the system's own dialogs are, to an element of a web page in a
  Chromium browser, and to a text field of a WPF app. WinUI and other frameworks
  draw their controls in one window too, and `type` and `key` are refused there:
  `set` fills a field, and `scroll` or `set` does what a drag would.
- Of a WPF app only a text field that can be written gets text and keys, not a
  rich text box, a table, a list or a button, nor the field of a combo box, where
  text chooses an option. Enter, a line break and Escape are refused, since they
  press the window's default or cancel button, which nothing names: `click` that
  button. The window itself gets none of them and no Space, so `key escape` closes
  no menu there, which it did not do in a run either. A tab in a text is refused,
  and `key tab` works. Each character is posted on its own and takes some 15 ms;
  `set` writes a long text at once.
- An app that allows only one copy of itself, and is open on the person's
  desktop, cannot be used there.
- Posted input is only queued. An app may ignore it and offhand cannot tell, so
  the caller reads the result back.
- A posted key or click can hold Ctrl, Shift and Alt, for the app it goes to
  alone. It cannot hold the Windows key. Two kinds of combination are refused
  there: an access key (`alt` and a character), which can press a control that
  nobody judged, and what copies, cuts or pastes, since the clipboard is the
  person's.
- A modifier is let go of once the app has answered often enough to have taken the
  key. An app that had many messages of its own waiting could take it later, as
  the plain key.
- A posted drag does nothing on a classic scroll bar, in a rich edit field, in a
  WPF app, and in the system's drag and drop, which a web page's `draggable`
  elements use too: these ask for the real pointer and button. `scroll`, `set`,
  and the buttons an app has for the same thing are the way there.
- The frame of a window (its title bar and borders) takes no posted click. `window`
  lines move and size it. A WPF app takes one only in a window that covers the
  top left corner of the screen.
- `offhand act` there names elements the caller has not seen. Each is checked by
  role and name when its line runs. `offhand mcp` shows the window first.
- Accessibility actions run with the watch window off; posted input does not.
- Some popups of the system are missing from the watch window. With several
  agents, watch windows overlap once no place is free.

## Linux

- Only a display of the same computer is used. A `DISPLAY` that names a host is
  refused, `localhost` included, so a display forwarded over SSH does not work.
- Two windows of one app with the same title at the same place cannot be told
  apart, and are refused.
- A window that another one covers gives a picture only under a compositing
  manager. A minimised window, or one on another workspace, gives none.
- GTK 3 keeps no cache of its elements, so a large window is read level by
  level: 12,036 elements took 1.36 s.
- Accessibility calls cannot write a field of a page in Chromium, so `set` types
  there, in auto and drive mode only.
- What a window line does depends on the window manager. Without one, or for a
  request it does not list, the line is `unsupported`. A place is reported after
  about 100 ms without a change.
- Reading a window or running `offhand doctor` starts the accessibility bus when
  it is not running.
