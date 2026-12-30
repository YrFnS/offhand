//! The `[drive]` settings.

use serde::Deserialize;

use crate::error::{Error, ErrorCode};

/// The longest `pause_grace_millis` may be. The grace is for the hand that
/// started the session's first batch or answered a question: it lets go of
/// the key or the button and comes to rest well inside a second, and the
/// default is 300. Each millisecond more is one in which the person's own
/// input does not pause that batch, and a first batch shorter than the
/// grace is not paused at all.
const PAUSE_GRACE_MILLIS_MOST: u32 = 1000;

/// The longest `clipboard_millis` may be: a batch that pastes ends that much
/// later.
const CLIPBOARD_MILLIS_MOST: u32 = 5000;

/// The longest `pause_quiet_millis` may be. A longer quiet time would make
/// resuming hang; ten seconds is also what one `wait` line may pause by
/// default.
const PAUSE_QUIET_MILLIS_MOST: u32 = 10_000;

/// The longest `type_settle_millis` may be: a batch that typed through a
/// lent key ends that much later, and a longer wait would read as a hang.
const TYPE_SETTLE_MILLIS_MOST: u32 = 5000;

/// The longest `button_down_millis` may be. The second press of a double
/// click goes out at most 350 ms after the first, with the look at what it
/// lands on, and 200 of them are the app's to answer the first click in
/// (the session's `double`); GTK and Qt take two presses for one double
/// click up to 400 ms apart. A button that stays down longer than this
/// takes from those 200 also where the look is fast.
const BUTTON_DOWN_MILLIS_MOST: u32 = 100;

/// The least `seen_millis` may be: five times the 10 ms a busy system may
/// leave a thread waiting for its turn, for a thread that has to have two.
/// Below it a good line fails on a computer that does nothing else.
const SEEN_MILLIS_LEAST: u32 = 50;

/// The most `seen_millis` may be. Nothing more is posted meanwhile, but a
/// watch that Windows removed is found out only then.
const SEEN_MILLIS_MOST: u32 = 5000;

/// The slowest `pointer_speed` may be, short of 0. A travel takes at most
/// a second (see the session's `travel`), so a slower speed would be cut
/// to that second on nearly every way longer than this many points, and
/// the setting would not say how fast the pointer goes.
const POINTER_SPEED_LEAST: u32 = 100;

/// The fastest `pointer_speed` may be. At this speed the pointer crosses a
/// 4K screen in a fifth of a second; faster still is a jump, which 0 asks
/// for without the reads each step of a travel costs.
const POINTER_SPEED_MOST: u32 = 20_000;

/// Whether auto mode may use the person's real mouse and keyboard. It
/// approves no risky step: those ask the person line by line, as ever.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Allow {
    /// Without a question about the mouse and the keyboard.
    #[default]
    Always,
    /// The person at the machine is asked once in a session, before its
    /// first line that needs them. No answer is a no, and so is a no, until
    /// the session ends.
    Ask,
    /// Never: auto mode then acts as background mode does.
    Never,
}

/// How drive mode posts real input, and auto mode for the lines it runs as
/// drive mode does, and how the person's own mouse and keyboard pause it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Drive {
    /// Whether auto mode may use the person's real mouse and keyboard, and
    /// no other mode: background mode never does, and drive mode is the
    /// person's yes to it. It is read when a session starts, so a change
    /// counts from the next one on. An agent that can write to the config
    /// file can change it, as it can every setting: where that must not be,
    /// keep the file out of its reach.
    pub allow: Allow,
    /// How long a `type` line waits after each character it types, in
    /// milliseconds, so that a slow app reads each one. 0 types without that
    /// wait. On Windows the next key waits for the app to have taken this one,
    /// too.
    pub type_pause_millis: u32,
    /// How long a key that a `type` line lent to a character stays lent
    /// after its last press, in milliseconds, before it is given back.
    /// Linux only: X sends a key and not a character, and an app that
    /// gets to the press after the key is given back reads nothing for
    /// it. A batch that typed through a lent key ends up to this much
    /// later, and so does a character that finds every spare key lent;
    /// nothing waits where none was lent. 0 gives back at once. At
    /// most `TYPE_SETTLE_MILLIS_MOST`.
    pub type_settle_millis: u32,
    /// How long a mouse button that offhand presses stays down before
    /// anything else is posted, in milliseconds. Linux only: a window
    /// manager that looks at each press before the app gets it needs that
    /// long to pass it on, or an app can take one click for two
    /// (`docs/limits.md`). Every press takes this much longer; a notch of
    /// the wheel does not. 0 lets go at once. At most
    /// `BUTTON_DOWN_MILLIS_MOST`.
    pub button_down_millis: u32,
    /// Whether a move of the person's own mouse pauses a drive session. A
    /// key or a button they press and a wheel they turn always do. False
    /// lets a bumped mouse pass, and with it a hand that moves the pointer
    /// away between offhand's own move and its click.
    pub pause_on_move: bool,
    /// How long after the first drive batch of a session begins, and
    /// after the person has answered a question, their input does not
    /// pause the session yet, in milliseconds: the hand that made the last
    /// click is still moving. Every later batch counts their input from
    /// its first moment, as 0 makes the first one do. At most
    /// `PAUSE_GRACE_MILLIS_MOST`.
    pub pause_grace_millis: u32,
    /// How long a paused session listens when it is told to go on, in
    /// milliseconds: it goes on only when the person used neither the
    /// mouse nor the keyboard in that time. 0 goes on without listening.
    /// At most `PAUSE_QUIET_MILLIS_MOST`.
    pub pause_quiet_millis: u32,
    /// How long offhand waits, after each event it posts, for its own watch
    /// of the person's input to see that event go by, in milliseconds. A
    /// line whose event is not seen by then fails, because a watch that sees
    /// nothing would not see the person either. A busy computer can need
    /// longer. Windows only. At least `SEEN_MILLIS_LEAST`, at most
    /// `SEEN_MILLIS_MOST`.
    pub seen_millis: u32,
    /// Whether `window front`, when the system does not bring the
    /// session's window to the front at the first request, presses and
    /// lets go of Ctrl once and asks again: a system gives the front more
    /// readily to the program whose input came last. The key goes to the
    /// app the person has in front then, where a lone Ctrl is not always
    /// nothing (rings around the pointer, Office's paste options, a screen
    /// reader that stops speaking, an action in a game), and no page of
    /// the system's makers says that it works. False asks once, and a
    /// window that stays behind is `refused` with the answer that a click
    /// by the person brings it forward. The key is the one input drive
    /// mode posts while its window is not in front.
    pub front_tap: bool,
    /// How long an app has to put a copy on the clipboard and to take a paste
    /// from it, in milliseconds. A batch with a `clipboard` line that pasted
    /// ends no sooner after its last paste, since what the person had there is
    /// then put back, and an app that is slower than this pastes that. At most
    /// `CLIPBOARD_MILLIS_MOST`.
    pub clipboard_millis: u32,
    /// How fast the pointer travels to where a line moves it, in screen
    /// points per second, along an eased way that starts and ends slowly,
    /// with each step of it a pointer move of its own. 0 jumps, as a move
    /// with no easing does, and is the default: an app that needs to see
    /// the pointer travel, as some need for a drag, is the exception.
    /// Otherwise at least `POINTER_SPEED_LEAST` and at most
    /// `POINTER_SPEED_MOST`. The pointer travels only inside the
    /// session's window: from a place outside it, or one the platform
    /// cannot read, it jumps. A drag on the agent's own desktop goes at this
    /// speed too, and with 0 at 1500 points per second: it never jumps.
    pub pointer_speed: u32,
}

impl Default for Drive {
    fn default() -> Self {
        Self {
            allow: Allow::Always,
            type_pause_millis: 5,
            type_settle_millis: 200,
            button_down_millis: 30,
            pause_on_move: true,
            pause_grace_millis: 300,
            pause_quiet_millis: 1000,
            seen_millis: 250,
            front_tap: false,
            clipboard_millis: 500,
            pointer_speed: 0,
        }
    }
}

impl Drive {
    /// Fails when a value is out of bounds. An error names the setting.
    pub(super) fn check(&self) -> Result<(), Error> {
        let (grace, quiet) = (self.pause_grace_millis, self.pause_quiet_millis);
        let (settle, down) = (self.type_settle_millis, self.button_down_millis);
        for (key, millis, most) in [
            (
                "clipboard_millis",
                self.clipboard_millis,
                CLIPBOARD_MILLIS_MOST,
            ),
            ("type_settle_millis", settle, TYPE_SETTLE_MILLIS_MOST),
            ("button_down_millis", down, BUTTON_DOWN_MILLIS_MOST),
            ("pause_grace_millis", grace, PAUSE_GRACE_MILLIS_MOST),
            ("pause_quiet_millis", quiet, PAUSE_QUIET_MILLIS_MOST),
        ] {
            if millis > most {
                return Err(Error::new(
                    ErrorCode::InvalidConfig,
                    format!("drive.{key} must be at most {most}"),
                ));
            }
        }
        if !(SEEN_MILLIS_LEAST..=SEEN_MILLIS_MOST).contains(&self.seen_millis) {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                format!(
                    "drive.seen_millis must be at least {SEEN_MILLIS_LEAST} and at most \
                     {SEEN_MILLIS_MOST}"
                ),
            ));
        }
        let speed = self.pointer_speed;
        if speed != 0 && !(POINTER_SPEED_LEAST..=POINTER_SPEED_MOST).contains(&speed) {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                format!(
                    "drive.pointer_speed must be 0, which jumps, or from \
                     {POINTER_SPEED_LEAST} to {POINTER_SPEED_MOST} screen points per second"
                ),
            ));
        }
        Ok(())
    }
}
