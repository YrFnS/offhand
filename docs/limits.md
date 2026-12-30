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
- A yes that lasts (`safety.send_minutes`) is for buttons of one name, in one
  window and on one site. A page whose address offhand cannot read, as Firefox's
  and those on Linux, is asked about each time, and so is a button in a dialog of
  the window. offhand does not see what is sent or to whom, so an agent can send
  anything there until the time is over. It ends with the session, and each run of
  `offhand act` is a session of its own.
- A yes given ahead (`offhand allow`) has the same bounds, for every session of the
  computer that runs the same program file: another copy of offhand asks as before,
  and so may one that runs as administrator when the command does not, or the reverse.
  It is on Windows only. Nothing says who started the command, so an agent may put
  the question, and only the person can answer it. The app has to stay open: its
  next window needs a new yes. While the command runs it counts as one more agent,
  so an agent may not press the stop key itself where one press of it stops all
  (`safety.stop_presses = 1`).
- What an agent draws (`circle`, `box`, `arrow`, `highlight`, `note`, `say`)
  stays where it was drawn while the window under it moves or scrolls. In guide
  mode it stays until `clear`, the next answer after a stop, or the end of
  offhand. In the modes that act it also goes by itself, `marks.stay_seconds`
  after the last line that drew, so a line that draws keeps what is there for
  that long again. An agent that keeps drawing keeps its drawings up, for no
  longer than the lines its session may run (`limits.session_lines`) times that
  time. With `offhand act` it goes when the command ends, and a dry run draws
  nothing.
- A shape is drawn at an element or a pixel of a window that shows, on the
  person's desktop only. An area is checked at its two corners: another window
  may cover its middle, and the shape is then drawn over that window. A session
  on the agent's own desktop draws no shape, and its `say` is drawn on the
  person's screen.
- A line that draws claims no window and needs no entry in the list of agents:
  a batch that only draws runs also where the session could not be told to the
  list, and `offhand agents` then does not say who drew.
- Every text an agent draws begins with `agent: `, which no line changes or
  leaves out, and nothing offhand itself shows begins that way. The words after
  that mark are the agent's, and may repeat what a page or a file told it: they
  are never offhand's own. A question of offhand's is a window with buttons,
  and nothing an agent draws has a button or takes a click.
- While a question of any copy of offhand is open, nothing any copy drew for
  an agent is shown, and nothing new is drawn; it comes back after the answer,
  without what had its time meanwhile. The question hides every drawing itself
  before it shows, that of a copy that is suspended too, and the copy that drew
  it shows it again at its next look, which a suspended one has once it runs.
  The frame and the bar of `[marks]` are in the same drawing and go and come
  back with it.
- One drawing can still stand beside a question, on Windows: that of a copy of
  offhand that runs as administrator, when the copy that asks does not. Windows
  lets a program change no window of one with more rights, so that copy takes
  its drawing away itself, a twentieth of a second later at most, and not while
  it is suspended. The question is asked all the same.
- A drawing can cover what is under it for as long as it stays.
  `marks.shapes_most`, `marks.text_chars` and `marks.stay_seconds` bound how
  much and how long, and no setting lifts them above 200 shapes and texts, 240
  characters and 600 seconds. A text is counted as it is shown, with a
  character that is shown as an escape at the full length of that, and one
  wider than 1200 pixels of a display at 100 percent is cut where its line is
  full, inside a word too.
- `marks.shapes_most` and the corner of `say` hold for each session by itself.
  Two copies of offhand, or the two sessions of `offhand mcp --desktop both`,
  can show twice as many shapes and texts, and each writes its `say` in the
  same corner: on Windows one text then lies over the other, and on Linux the
  later one is put next to what is there.
- The person cannot take one shape or one text away. `clear` is a line of the
  agent's, and the stop key takes all of them away with the session.
- A copy of offhand that is ended takes what it drew with it. One that is
  suspended and not ended takes nothing away until it runs again.
- The bar of `[marks]` has no buttons, since clicks go through it. The stop key
  stops the session, and a question has its own window. The frame of `[marks]`
  is drawn only where the element's window shows, and not for a point.
- Input is watched while a batch acts and not between batches, by the privacy
  rule. In drive mode a person's input between two batches pauses nothing.
- Each run of `offhand act` is a session of its own. The person's input in its
  first `drive.pause_grace_millis` (300 ms) does not pause it, as in the first
  batch of any session, and a pause of the run before does not hold it back. No
  file keeps a pause: an agent could delete it, as it could write a yes.
- A new task that is typed while `offhand run` goes on takes real keys. In drive
  mode, and in auto mode while a line uses the real mouse or keyboard, typing is
  the person's own input, which pauses the session, and the run ends there. Type
  it while the model is asked.
- With `run.lines_as_they_arrive` a reply that goes wrong further down has run the
  lines before that place. In drive and auto mode replies are read whole: a
  person's input is watched while a batch acts, and not while offhand waits for
  the next line.
- A question shows the number of characters bound for a password or card field,
  and never the text.
- On Windows the question is a small window that stays above the others and
  takes neither the keyboard nor the front. Only a click of a mouse or a
  touchpad at the machine answers it. No key does, Esc included, so a person who
  works by keyboard alone cannot say yes. A finger or a pen on the screen does
  not answer it. A click in its first half second is ignored.
- A click that a program sends does not answer the question, with one
  exception: a program that Windows lets send input as the machine's own. That
  is a driver, or a program with the right Windows calls UIAccess, which some
  tools for assistance and for remote control have. Not run: a click through
  Remote Desktop, a click made with Mouse Keys, where a key of the number pad
  clicks, and a person's click while a window of a program run as administrator
  is in front.
- The person cannot move that window, and it covers what is under it until it
  is answered or its time is over. The stop key stops the session and leaves the
  question on the screen until then. A question that does not fit the display
  whole is not asked, and the line is refused.
- One question is on the screen at a time. A second offhand that asks meanwhile
  waits, and the wait is part of its question's time: if that ends first, the
  question was never shown and its line is refused.
- `harness.pictures` sends no picture of a window in which offhand found a field
  for a password or a payment card. An app that gives other programs no elements
  has such fields and offhand cannot know it, so a picture can show what is in
  one. The setting is off unless the person turns it on.
- When `offhand run` ends as done, the model said so and the window read the
  same twice, or that only the texts the model had been told of kept changing, as
  a clock does (`run.changing_texts`). It is no proof that the window shows the
  task done.
- Agents see each other only when they share one `agents.folder` and all have an
  offhand that keeps the list. `offhand act` holds its window for its one run.
- The browser chooses the window that shows an address. When `open` brings a page
  into a window that another agent works, the line fails and says so, and the
  page stays there. A page that opens there later than
  `limits.settle_most_millis` goes unsaid.

## All systems

- Before the real mouse presses, offhand asks the app what is there, and presses no
  button, link or the like with a risk word that is over the element. An app that
  does not say is clicked all the same, unless the snapshot lists such a button
  there. At a pixel offhand goes by the innermost thing the app names, not by a
  button around it.
- A drag with the real mouse holds the button about 0.9 s longer than a click
  does: it rests two points short of its end, before its last move and before
  its release, so that an app with a drag and drop of its own takes the drop.
  What is at the end is judged before the press and once more before the
  release. A button with a risk word that has come there by then, as a place to
  drop on that a page shows once a drag has begun, ends the drag, and nobody is
  asked while a button is down. A page that moves the dragged element under the
  pointer itself puts that element on the end: when its name has a risk word,
  the drag is refused this way. A window that comes over the end by then ends
  the drag too. What comes there after that last look gets the release.
- A drag that ends early, by that, the stop key, the person's own input, a window
  that is no longer in front or anything else, goes back to where it began and
  lets go there. That move is the one thing a session posts after the stop key
  or a pause, besides letting go of what it holds down. What the app did as the
  pointer moved can stay. Nothing is judged on the way back or at the start
  again, so a cut drag is let go where it began, whatever is there by then: what
  the app has scrolled or put there, or a window that has come over the start,
  gets the release. A pointer that the person's own hand has moved is not taken
  back, and neither is one whose place the desktop does not say: the button
  comes up where it is, and an app can drop there.
- The last three moves of a drag stay inside the element it ends on. On one less
  than five points wide or high, two of them can be the same place, or all
  three. Whether a page drops there was not run.
- `hold mouse`, `move` and `release` are no `drag`: they rest nowhere, what is
  under the pointer is not judged before the `release`, and nothing goes back.
  Whether a page takes a drop from them was not run.
- A click on a point where the app names only the window itself asks the person
  when the window's title has a risk word, though nothing may be there. A system
  names the window also for a control that the app draws and does not expose, so
  the title is all that would stop such a press.
- A table is told by its rows where its app lists rows, or cells with a place on
  the screen. One with another table in it, or with more than six controls in one
  cell, is listed as anything else is. JSON lists every element alone.
- `offhand setup` looks at the settings file each of Claude Code, Codex, Cursor
  and OpenCode keeps for all your projects, not at those inside a project. It
  leaves a JSON file with comments alone and says so, and it does not notice
  when an entry it finds starts an `offhand` that is no longer there.
- An app that `[apps]` keeps out goes by the name `offhand apps` lists. Apps that
  share a program share that name, as Store apps do on Windows
  (`ApplicationFrameHost`) and scripts do under their interpreter, and an app in
  Flatpak can be listed under the name of another program. `open` can start a
  hidden app that a launcher of another name starts. Its window is then not shown
  to the agent. A notification that a hidden app sends through another program,
  as `notify-send`, under another name than its own is shown.
- A key in the system's key store is safe from other people and from a config file
  that names another host, and not from a program that runs as you: Windows and
  the Secret Service give it to any of them.
- `offhand mcp --http` is plain HTTP inside this computer. Its client sends the
  token to whatever listens on the port, so while offhand does not run, a program
  of another person on the same computer could take the port and be sent it.
  Delete the token file if that may have happened. A program that runs as you can
  read the file.
- `offhand mcp` holds one session for as long as the server runs: its windows,
  the snapshot, the picture, a stop and a pause are kept in the server's own
  process, and no call names a session by a handle. A name given to `observe` is
  all that a later server goes on with (below).
- A server of `offhand mcp --http` whose client went away without ending the
  session has to be started again: a second client gets no session.
- A scroll can run and change nothing, because some controls ignore the wheel.
  The caller has to look.
- After a batch, offhand reads until two readings match, within
  `limits.wait_millis`. A change that comes later is seen by the next reading.
  When only the focus, a state or a place changed by then, `act` says that it may
  be early.
- A dialog that a web page draws inside itself is no window of the system, so
  typing is not stopped by it.
- `open` reads an address strictly. Text that looks like a path, and `file:` and
  `shell:` addresses, are refused before anybody is asked.
- `close` tells an app the session opened by its process: a new one of the name
  `open` was given, and the only new one when the session next read a window. An
  app that opened its window in a process that ran already is asked about, and so
  is one listed under another name than the one it was opened by, or one with a
  window that came after that read, which may be the person's. On Linux a window
  that takes no message to close (`WM_DELETE_WINDOW`) stays.
- `upload` fills the dialog that is open and opens none itself. On Windows it
  tells the common dialog in the look it has had since Vista, by numbers that
  Microsoft does not promise; the older look, a dialog that saves and one that
  picks a folder are not told, and then nothing is handed over. On Linux it
  tells the dialog of GTK 3 that belongs to the app itself, on the agent's own
  desktop: not one of GTK 4 or Qt, nor one that a desktop portal shows. GTK
  remembers that its field for a path was shown, so the next dialog of the
  person's apps may show it too. It takes one file on a disk of this computer,
  by its whole path, and no name that starts with two slashes.
- A session with a name is gone on with in its windows, and with its count of
  lines. Nothing else comes back: no snapshot, no number, no yes of the person
  and no app it may close unasked. On the agent's own desktop a session has no
  name, since its windows end with the server.
- `clipboard set` and `clipboard clear` hold for their own batch, whose end
  gives back what the person had there. An app that takes a paste later than
  `drive.clipboard_millis` after the key pastes that instead. They need auto or
  drive mode, and the person's own desktop. One agent at a time has it: another
  is `refused` until that batch ends.
- `hold` lasts to the end of its batch at most. While something is held only
  lines run that use the pointer or the keyboard, and `wait` with a time. What
  is held is held for the person too: a key they press then is pressed with it.
- An offhand that is killed with a key held (`kill -9`, the Task Manager) leaves
  it down until somebody presses that key. Ctrl+C and a request to end let go of
  it first.
- `clipboard get` reads text only. A program that puts a password there with no
  mark that it is one is told from nothing else, so only the question to the
  person stands before it.
- A move or resize is refused, and never cut to fit, when less than 64 by 64
  points of the window would show or when it is larger than all displays
  together. Such a window has to be resized first.
- A system gives the handle of a closed window to a new one. offhand tells the
  two apart by the process that made them, so a new window of the same app that
  gets the handle passes for the old one, in a session and for a mark that
  `offhand observe` printed. Each element is checked again before a line acts on
  it. Where the system names no process, a mark holds the handle alone.
- A window line drops the picture that points are counted from, even when the
  line is refused.
- How often and how far a picture is made smaller is fixed.
- A heading with no letter in it, as a year, is listed as `text`.
- The line `open in it:` names what the system says the window owns, and what the
  window lists as a dialog, or as a menu with its items one below the other. A
  popover that an app draws as a plain group is not told. Neither is an alert that
  is a window of its own and owned by none: `offhand windows` lists that.
- `numbers` marks the elements that take a command and have a place on the
  screen. A canvas has none, so there a point is still guessed. An open menu or
  dialog has a window of its own, which the picture does not show.
- `offhand screenshot --out` replaces a file of that name without asking.
- No agent can tell another agent's press of the stop key from the person's. So
  while several run, they press it by turns: `key esc*2` then takes longer than
  the time in which two presses are a stop, and an app that wants a fast double
  press does not get one. One press of an agent's and one of the person's within
  that time still stop the others.
- The tokens `offhand run` tells of are what the model's service said a reply
  cost: offhand counts none itself and cannot check them. A reply that ended the
  run with no step is in no sum. A step that asked again after a request that
  failed is in none either, though that request may have cost nothing.

## Windows

- A `key` line names a punctuation key by what it gives with nothing held on the
  keyboard layout of the window in front. A mark that takes Shift there, as `?`
  often does, is refused with the line that presses it. The agent's own desktop
  presses none: text goes there with `type`.
- Taking the keyboard focus brings a window forward, so on the person's desktop
  `focus`, `type` and `key` need drive mode.
- On the person's desktop a `click` on an element behind the window in front is
  refused when the element can be both pressed and selected, as an item of a
  list or a tree can: one such press, on an item of Character Map's open list of
  fonts, brought its window forward. `select` chooses the item where it is, and
  `click` works once its window is in front. Let through are every list item
  and every tree item of a Windows Forms control that answers UI Automation
  itself, as those of an app on .NET do, and every list item of a window of
  Chromium that does, which is Edge, Chrome and an app built on Electron or
  WebView2. Three kinds of item are not, whatever made them. One is an item of
  a drop-down list: one that has a combo box above it, or whose list is another
  window than the one acted on. Another is an item in a window that another
  window owns, as a dialog is, and as the list is that a control which is no
  combo box drops down in a window it owns: no press in such a window was
  measured. The third is an item of a control that Windows answers for in the
  app's place: a list view item of Windows Forms on .NET Framework is one. Its
  press through UI Automation was measured in two runs: in one it put a mouse
  button down on the list and brought its window forward with the keyboard, in
  the other the call failed and nothing changed. Where offhand cannot read what
  is around an item, it refuses the `click` and says that. Not all of what is
  let through was measured. A test presses an item of one tree, one list
  box and one list view of Windows Forms on .NET, as PowerShell 7 runs it, and
  of one list of a page in Edge, behind another window on GitHub's runner of
  Windows Server 2025. It holds each press to leave that window, the keyboard
  and the pointer alone and to take effect, and the rest is taken to do as
  those do. What the press runs is the app's or the page's own handler, as
  with any `click`. An element that names no framework stays refused, since
  Character Map's item names none: a list item of a list box of Windows Forms
  on .NET Framework, as Windows PowerShell runs it, and one of a plain Win32
  list box are refused, though their press moved nothing there.
- While a window of a program run as administrator is in front, Windows drops
  what offhand posts and hides what the person does. A line that posts input
  then fails, and the session is paused.
- Windows sometimes leaves an app that has just started behind another window.
  Drive lines are refused until it is in front.
- Nothing takes back what Windows was asked to open. An `open` that failed
  because Windows gave no answer in time can still bring its window later, so
  look for that window before you try again.
- Nothing takes back an action either. One that its app has not answered after
  `limits.request_millis` ends with `io` and says that it may have been done.
  UI Automation goes on waiting for that call, for up to 15 times the limit, and
  the app can still do it then: a line that is run again without a look can do
  it twice. `observe` first.
- A read of all of a window has 15 times `limits.request_millis`, once its app
  has answered a message within the limit. A read of one element, as before an
  action on it, waits for a busy app for `limits.request_millis` and then ends
  with `io`: nothing was asked of the element.
- Windows calls a window hung some 5 seconds after its thread last took a
  message. From then on a read of the window, of what moved in it, of one listed
  element, of the one that has the keyboard or of what is at a point, a picture
  of the window, and an action on an element end at once with `io`, which says
  that the window is not answering Windows. Nothing is asked of the app and
  nothing is sent to it, so nothing is done when it answers again. `observe`
  once it does. UI Automation answers for such a Win32 window without its app,
  which is why: an element read with no name, a press was said to be done and
  reached the app when it took messages again, and a set was said to have had
  no answer in time though nothing went to the app.
- On the agent's own desktop a click, a turn of the wheel, a key, a text and the
  press of a drag are not posted to a hung window either, and end with the same
  `io`: a posted message waits in the window's queue, and the app acts on it
  when it takes messages again. The button of a drag that is down already comes
  up all the same: its moves, its release and its letting go are posted to a
  hung window, and the app takes them when it answers. A drag to a numbered
  element is not dropped there, though. Nothing says what is at its end any
  more, so the line ends with `refused` and the drag is let go, which drops
  nothing. `window close` is posted without asking whether the window is hung,
  and the app takes it when it answers.
- A window inside another can hang alone, when another thread made it, of its
  app or of another. A read of all of the window then lists one element in its
  place and nothing of what is in it: a group with the title that Windows holds
  for that window, `disabled` and `text-unread`. Where UI Automation says
  nothing of that window, the element comes last, right below the window
  itself. The rest of the window is read and acted on as before, and what moved
  in it is answered. A read of that element says why, with an `io` that a
  window inside the window is not answering. The same `io` ends a read of or an
  action on an element that an earlier snapshot listed in that window, a read
  of what is at a point in it, and input posted to a point or an element in it.
  Once that window answers, the number of an element that came last in this way
  names nothing: a read of it or an action on it ends with `stale_ref`, so
  `observe` again. A picture of the window is asked for as before, and Windows
  did not draw one in the run of a test: it ended after `limits.request_millis`
  with the `io` of a window whose app did not draw it in that time, which says
  that the app may be busy or hung. Two things are not told of: a part with no
  window of its own, as the page that a browser shows, which can hang while the
  browser's window answers;
  and a window that stopped taking messages less than those 5 seconds ago,
  which is waited for as a busy one is.
- Protected video comes out black in a picture, with no warning.
- A typed key waits in its app's queue, so offhand types the next once the app
  has answered often enough to have taken it, for 3 seconds at most. A dialog that
  the key opens is seen before the next key goes out. The rest of the line is not
  typed for an app that is busy for longer. An app that has many messages of its
  own waiting, and one run as administrator, can still be given a key too early.
- A page script that blocks for more than 150 ms can give an old answer. Where the
  snapshot lists another button, link or the like with a risk word at that point,
  offhand asks for about a second before it presses. A page that blocks for longer
  is still taken at its old answer, and so is one where the button came or moved
  there after the snapshot, or does not say that it takes a press. An app slower than the double-click time sees two
  single clicks. Before a drag on the agent's own desktop drops, the page has
  500 ms.
- After Escape closes a menu of the menu bar of a Windows Forms app, the bar goes
  on waiting for a key, and the next arrow opens a menu. A second Escape ends
  that.
- A Windows Forms app answers nobody while a dialog is open that an accessibility
  action opened. Its buttons and menus are pressed by a click instead. A link
  label, a control the app draws itself, a table button that is partly scrolled
  out of view and, in an app with the accessibility of before .NET Framework 4.8,
  every table button still go through the accessibility action.
- `set` on a date picker of Windows Forms ends with an arrow key, which is what
  tells its app. The app can hear of another date or two just before, as while a
  person types one. One of .NET Framework is listed without its date. On the
  agent's own desktop, typed digits reach a picker that had no key yet only after
  `key "right"`, which selects the first part of its date.
- Chrome puts what a line did in a minimized window into its list of the page
  only when the next line acts there, or once the window is back. `set` and a
  press do their work, and a snapshot can still show the page as it was. Run
  `window restore` before you judge what came of them.
- Firefox answers `collapse` on an open list of a page with success and leaves it
  open. `select` on the option that is chosen already closes it.
- Firefox offers `set` on a slider of a page and refuses the value. Nothing is
  changed, and the line says so.
- A window that a browser draws and that holds no page, as the one in which
  Firefox asks for a profile, is read `web.page_reads` times over, since nothing
  tells it from one whose page is still to come. That took 0.3 s in place of
  0.02 s, and the answer says that no page was read.
- An editor that a web page draws, in a browser or in an app built on one, can
  drop a text that `set` gives it and take keys only. `set` reads such a field
  back and fails. On the person's desktop Chromium takes no posted key while its
  window is behind, and brings the window forward when a field of it is given the
  keyboard (Edge, seen 2026-12-26), so background mode cannot type there. The
  agent's own desktop can.
- A slider or list that a web page builds from other elements is offered `set`,
  because nothing tells it apart. The line then fails and says where to look.
- A slider of an older Windows control or of Windows Forms that only takes a
  number by its range is not offered `set`: its app may never hear of it.
- An empty cell of a table in a Windows Forms app that keeps the accessibility of
  before .NET Framework 4.8 is listed as `(null)`, which is what the app says.
- The cells of such a table have no runtime id, and neither has anything else
  inside it. A window with elements like that, when one of them may hold
  something, is read by two requests for all its elements, and the second
  cannot tell what is inside a password field. If the app puts a password field
  in the place of such an element between the two requests, and inside the
  field is an element of the same kind and name, the text of that element is
  listed as plain text. No control that comes with Windows was seen to do this.
- Such a window reads slower when most of its elements hold nothing: one of
  1,500 labels and a table of one cell took 5.76 s, and 4.16 s when only the
  elements that may hold something were asked a second time (a debug build, on
  a PC in use).
- A list or table can make the elements of its rows only as they come on screen,
  as those of WPF do. The others are in no snapshot, so a search names the list
  and does not look through them. That a list does so is told from its own word
  for its rows or its height. A tree view, and a list a web page builds that
  way, does not say it.
- A window with more elements than `limits.snapshot_elements` is not read again
  for a name while a look says that nothing on screen moved since it was last
  read: the name is looked up in that reading. It is the snapshot the caller was
  last given, or the one a `wait "text"` line before it in the same call made. A
  second element of that name that came since and is not on screen, or is a
  password field, is then not seen, and the line acts on the one the reading
  listed, where a read would refuse the name as that of two. A call that changed
  nothing on screen is answered after one look and leaves the snapshot as it
  was, so a name in the next call is looked up in a snapshot from before that
  call's press, and the second element can be one that the agent's own earlier
  press brought. A line by number on that snapshot acts on the same element.

- What was copied in a way that only its app can give, as an attachment dragged
  out of a mail program, cannot be put back. So no `clipboard` line changes it.
- `offhand-panel` stays behind its icon in the notification area when its
  window is closed. Windows may put a new icon into the overflow of that area,
  behind the arrow beside it, where only the person brings it out. The program
  and a task of the window go on all the same.
- Slint, which that window is made with, does not tell the program whether
  Windows took the icon. While Explorer is not running or does not answer, a
  closed window has no icon to come back by, until Explorer starts again and is
  given the icon. A task that is in the list of agents is stopped meanwhile by
  the stop key, by `offhand stop`, or by the Stop of a second `offhand-panel`.

### The agent's own desktop

- Windows refuses real input and a picture of the whole display there. offhand
  uses accessibility actions, posted messages and pictures of single windows.
- A date, time, month or week field of a web page takes only keys, so `set` on one
  posts them, part by part, with the watch window on. The page is told of each
  key and sees other dates on the way. A field that can only be read is offered
  `set` all the same, and the line then fails. On the person's desktop the line
  always fails: there `focus` each part in turn and `type` what goes into it.
- The clipboard is shared with the person's desktop.
- Typed text and keys go to a control that is a window itself, as those of Windows
  Forms and of the system's own dialogs are, to an element of a web page in a
  Chromium browser, and to a text field of a WPF app. WinUI, Firefox and other
  frameworks draw their controls in one window too, and `type` and `key` are
  refused there: `set` fills a field, and `scroll` or `set` does what a drag
  would.
- While its window is minimized, a web page or a WPF app takes no text and no
  key there, so those lines are refused until `window restore`. A window of
  Windows Forms takes them as it is.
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
- Some file managers show a window of their own in the place of Windows' file
  dialog, and Windows opens it on the person's desktop, whichever desktop the app
  that asked is on. offhand cannot read or move it. It tells the agent when a
  window opened there within some 15 seconds of a line, and cannot tell it from
  one that the person opened meanwhile.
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
- The watch window lets clicks through, so nobody can drag or close it. While a
  run lasts, move and size it in the config file: `corner` and `side_pixels`
  under `[watch]`. `show` is read when a run starts.
- Some popups of the system are missing from the watch window. With several
  agents, watch windows overlap once no place is free.
- No tooltip shows there, since that desktop has no pointer. Where the app gives
  its text out, as WPF and web pages do, the text of the element has it:
  `observe` with `within` and `from`. Windows Forms gives none.

## Linux

- Only a display of the same computer is used. A `DISPLAY` that names a host is
  refused, `localhost` included, so a display forwarded over SSH does not work.
- A menu or a list whose app names no window that it belongs to counts as another
  window, so drive mode refuses a click on what lies under it, its own items
  included. GTK and LibreOffice name it.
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
- A picture of a window whose app does not answer, or has not drawn yet, can
  hold pixels of a window that was in front of it. offhand waits for no
  drawing, and nothing tells those pixels from the app's own.
- GTK 3 keeps no cache of its elements, so a large window is read level by
  level: 12,036 elements took 1.36 s.
- A program built on GTK 4 gives no place on the screen for its windows and
  what is in them: asked where on the screen one is, GTK 4.12 and later answer
  with the corner of the screen and the element's size (4.12, 4.14 and 4.22 by
  their source; 4.22 was run). offhand takes that for no place only once two
  elements of the window show it: each is at a place of its own in the window,
  away from its corner, and both are said to be at the corner of the screen.
  They are looked for 8 levels deep, among the first 64 elements of each. The
  window is then found by its title alone, and only when the window manager
  lists it and lists no other window of its process under that title: two
  windows of it with one title are refused, so is one whose accessible name is
  another than its title, and so is one the window manager does not list.
- A GTK 4 window that holds no two such elements is refused, unless it is at
  that corner of the screen itself and as large as its frame is said to be.
  With one such element in it, what is in it is then read with no place; with
  none, with the places its app gives.
- GTK 4.6 to 4.10 answer with the place in the window instead (by their source;
  not run), which those elements show to be places. A window of theirs is
  refused unless it is at the corner of the screen. Ubuntu 22.04 has 4.6.
- The elements of a GTK 4 window have no place, so none is clicked at and none
  is named at a point of the window. `click`, `set` and `toggle` in background
  mode go through accessibility calls and need none: a press of a button and a
  text set in a field showed in the next read.
- `toggle` on a check box of a GTK 4 window is refused: GTK 4 gives a check box
  no action to call (4.22, by its source, and run). A button has `click` and a
  switch `toggle`.
- GTK 4 refuses to give an element the keyboard on request (`GrabFocus`, by its
  source; not run), so nothing offhand does moves the keyboard to a field of
  such a window.
- A read of a window ends at 50,000 elements, and the snapshot then says that
  there are more.
- A program built on Chromium, a browser or an app, lists its page only when it
  was started with `--force-renderer-accessibility`. `open` does not add that; a
  snapshot without the page says so.
- X11 keeps nothing that was copied, only the app does. offhand holds what the
  person had there after a `clipboard` line, and hands it to the desktop's
  clipboard manager when it ends. With no manager running, such a line changes
  nothing unless the clipboard is empty. An offhand that is killed hands on
  nothing.
- A description is read only as the name of a control that has none, and of its
  relations to others only the one to its label is.
- Accessibility calls cannot write a field of a page in Chromium, so `set` types
  there, in auto and drive mode only.
- An X server or an app that answers late ends the command with `io`: after
  `limits.request_millis` for connecting, for one answer, for a list of the
  windows and for a picture, and after ten times that for the read of a window
  or an action in it. Typing has the limit of each wait alone.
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
- offhand never switches accessibility on for the session, since that writes a
  desktop setting. On a desktop with no screen reader it is off, and an app that
  looks at the switch gives offhand no elements until the person switches it on:
  `offhand doctor` says when it is off, and with which command. GTK 3 apps were
  read with it off; no other toolkit was run that way.
- A `focus` on a text field that holds text takes the X primary selection, also
  in background mode: GTK selects the field's text, so what the person had
  selected for a middle-click paste is replaced. The clipboard is not touched.
  Run on GTK 3 on Ubuntu; other toolkits were not run.
- Of Qt 5 and Java Swing one sample window each was run, on Ubuntu: a button,
  a greyed button, a checked box and a text field came with their roles, names
  and states; a press, a set and a toggle through accessibility calls showed in
  the next read; and a text typed after a click on the field arrived whole and
  in order, after the text that was there. No Electron window was read: the
  test image has no Electron app.
- A button that offhand presses on Linux stays down for 30 ms before anything
  else is posted; a notch of the wheel does not. The X server gives an app a
  posted press twice, once as the test device's and once as the pointer's, and
  a window manager that takes each press to pass it on, as openbox does, holds
  the second one back. Released at once, the button was up before that one
  came, and Qt 5.15 took it for a second press: one click was a double click,
  which selected the word in a field, and the typed text took its place. Read
  from the sources of Qt, openbox and the X Input protocol and from the order
  of the events the Qt field saw. Nothing tells offhand that a press was
  passed on, so a window manager that needs longer than that brings it back.
- Notifications can be read, pressed and dismissed on the agent's own desktop
  only, where offhand is the service that apps show them to. On the person's
  desktop their own service has them: D-Bus has no call that lists what it
  shows, and an app takes the press of an action from that service alone. What
  is kept has no picture, and after 50 the oldest is let go. On Windows only a
  program that was installed as a package may read notifications
  (`UserNotificationListener`), which offhand is not.
- The agent's own desktop needs `Xvfb` and `dbus-daemon`, which offhand looks for
  in the folders of `PATH` and never installs. The question to the person and
  the stop key stay on the person's display, so without one, or on XWayland, no
  line acts there.
- On that desktop `open` starts an app by its name only, no address and no
  folder. An app whose program runs already outside it is refused, since one
  that allows a single copy could open its window in front of the person. A
  script that starts an app under another name is not told apart, so an app that
  ends at once with no window is reported as that.
- Typing, keys and the mouse there are real input to that desktop's own X server,
  and go only to the window a line names: it is brought to the front there first.
  The refusals are those of Windows, so `move`, access keys and what uses the
  clipboard are refused although that desktop has a pointer and a clipboard of its
  own.
- The watch window takes the picture of the whole screen of that desktop every
  `refresh_millis`, so it lags by as much. X has no way to keep a window out of a
  picture of the screen, so while offhand takes one that the watch window would be
  in, it is gone for about a tenth of a second. The person's own screenshots show
  it.
- When a drag is cut short in a window that fills the screen, the button comes up
  where it went down, since there is no place beside the window.
- The apps there run as the person, with their files and settings. An app that
  clears its environment and shows no window can outlive the session. When
  offhand is killed, the X server and the session bus end with it, and with them
  every app that has a window; the folder it kept them in goes with the next
  desktop.
- `open` watches the program it started for 200 ms. One that fails later is
  reported as opened, so look for its window.
