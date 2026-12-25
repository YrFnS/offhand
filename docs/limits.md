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
- A page script that blocks for more than 200 ms can give an old answer, and an
  app slower than the double-click time sees two single clicks.
- A slider or list that a web page builds from other elements is offered `set`,
  because nothing tells it apart. The line then fails and says where to look.

### The agent's own desktop

- Windows refuses real input and a picture of the whole display there. offhand
  uses accessibility actions, posted messages and pictures of single windows.
- The clipboard is shared with the person's desktop.
- An app that allows only one copy of itself, and is open on the person's
  desktop, cannot be used there.
- Posted input is only queued. An app may ignore it and offhand cannot tell, so
  the caller reads the result back.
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
- A character that no key of the layout gives is typed on a spare key, which
  gives it for `drive.type_settle_millis` (200 ms) after the press. An app that
  gets to the press later than that reads nothing or another character, and
  offhand cannot tell: the caller reads the field back.
- A window that another one covers gives a picture only under a compositing
  manager. Its own menu or tip is no such cover, and is in the picture where it
  lies over the window; under a compositing manager it is not. A minimised
  window, or one on another workspace, gives none.
- GTK 3 keeps no cache of its elements, so a large window is read level by
  level: 12,036 elements took 1.36 s.
- Accessibility calls cannot write a field of a page in Chromium, so `set` types
  there, in auto and drive mode only.
- What a window line does depends on the window manager. Without one, or for a
  request it does not list, the line is `unsupported`. A place is reported after
  about 100 ms without a change.
- `window restore` never brings a minimized window back on Linux. The request for
  that is to show the window again, and the window manager then decides whether
  it gets the front and the keyboard, as openbox gives it. Nothing says so
  beforehand, so the line is refused and names `window front`.
- `window front` is refused for a window on another workspace, since the window
  manager could switch the person's. So is `window maximize`, which needs it.
- A request to change a window cannot be taken back. When a window manager or an
  app hangs, the line is refused and the change may still come later.
- A window that comes to rest beside the place it was asked to is asked once
  more, so it can be seen to jump by a few points.
- Reading a window or running `offhand doctor` starts the accessibility bus when
  it is not running.
