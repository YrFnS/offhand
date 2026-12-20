//! Every setting and its default.

use serde::Deserialize;

use crate::actions::{Key, KeyCombo};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::safety::RiskRules;

mod built_in;
#[cfg(test)]
mod built_in_tests;
mod drive;
mod floor;
#[cfg(test)]
mod floor_question_tests;
#[cfg(test)]
mod floor_tests;
mod harness;
mod run;
mod timing;
mod watch;

pub use drive::Drive;
pub use harness::{Harness, HarnessName};
pub use run::Run;
pub use timing::TimingLog;
pub use watch::{Corner, Watch};

/// The config file. A missing key keeps its default; an unknown key is an
/// error, so a typo cannot silently do nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// The mode used when a call names none.
    pub default_mode: Mode,
    /// The desktop background mode works on when a call names none.
    pub default_desktop: Desktop,
    pub actions: Actions,
    pub drive: Drive,
    pub harness: Harness,
    pub limits: Limits,
    pub run: Run,
    pub safety: Safety,
    pub screenshot: ScreenshotSettings,
    pub timing: TimingLog,
    pub watch: Watch,
    pub web: Web,
}

/// What a command does when its line leaves a choice open.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Actions {
    /// How many wheel notches a `scroll` that names no amount turns. At
    /// least 1.
    pub scroll_amount: u32,
}

impl Default for Actions {
    fn default() -> Self {
        Self { scroll_amount: 3 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    /// The most commands one batch may hold. At least 1.
    pub batch_lines: usize,
    /// The most bytes `offhand act --stdin` reads from standard input.
    /// Input that holds more runs no line. At least 1, at most
    /// `STDIN_BYTES_MOST`.
    pub stdin_bytes: usize,
    /// The most elements one snapshot prints. At least 1.
    pub snapshot_elements: usize,
    /// The most characters of a name or a value a snapshot prints. At
    /// least 1.
    pub snapshot_text_chars: usize,
    /// The longest one `wait` line may pause, in milliseconds. At least 1.
    pub wait_millis: u32,
    /// The most times one key press may repeat, as in `tab*3`. At least 1.
    pub key_repeats: u16,
    /// The most characters one `type` line may send. At least 1.
    pub type_chars: usize,
    /// The most characters one `set` line may put in a field. At least 1.
    pub set_chars: usize,
    /// The most steps one `scroll` line may ask for. At least 1.
    pub scroll_steps: u32,
    /// The most app names the error of one `open` line lists, when its text
    /// picks no app or more than one. 0 lists none, only how many there
    /// are.
    pub open_names: usize,
    /// The most lines one session may take up in its life. At least 1.
    pub session_lines: usize,
    /// The longest one request to an app may take, in milliseconds, so a
    /// hung app fails a call instead of hanging it. At least 1.
    pub request_millis: u32,
    /// The most times a batch that acted looks at its window again for a
    /// change, before it reports that it saw none. 0 looks not at all. At
    /// most `CHANGE_LOOKS_MOST`.
    pub change_looks: u32,
    /// How long such a batch pauses between two of those looks, in
    /// milliseconds. 0 looks again at once. The pauses of one batch, one
    /// fewer than its looks, may together take no longer than
    /// `wait_millis`.
    pub change_pause_millis: u32,
}

/// The most looks `limits.change_looks` may ask for. Each look sends an app
/// a request or two for every element it reads, up to
/// `limits.snapshot_elements` of them, and no other setting bounds that
/// when the pause between two looks is 0.
const CHANGE_LOOKS_MOST: u32 = 20;

/// The most `limits.stdin_bytes` may be. The input is held in memory
/// whole, so a bound a config could raise without end would be no bound:
/// the agent that writes the input can edit the config file too.
const STDIN_BYTES_MOST: usize = 64_000_000;

impl Default for Limits {
    fn default() -> Self {
        Self {
            batch_lines: 50,
            // A batch at the default limits fits twice over: 50 lines,
            // each at most a `set` of 10,000 characters, and no character
            // needs more than 4 bytes of UTF-8 as it is written, but `"`,
            // `\` and a line break, which take 2. That is about 2 MB; the
            // rest is room for longer escapes and blank lines.
            stdin_bytes: 4_000_000,
            snapshot_elements: 500,
            snapshot_text_chars: 80,
            wait_millis: 10_000,
            key_repeats: 50,
            type_chars: 10_000,
            set_chars: 10_000,
            scroll_steps: 100,
            open_names: 10,
            session_lines: 500,
            request_millis: 3000,
            change_looks: 3,
            change_pause_millis: 150,
        }
    }
}

/// How a picture of the screen is taken.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScreenshotSettings {
    /// The most pixels the longer side of a screenshot holds. A larger
    /// capture is scaled down to it. At least 1.
    pub side_pixels: u32,
    /// The `observe` of `offhand mcp` adds a picture of a window that holds
    /// fewer elements to act on or read than this. 0: only when asked.
    pub few_elements: usize,
}

impl Default for ScreenshotSettings {
    fn default() -> Self {
        Self {
            side_pixels: 1568,
            few_elements: 10,
        }
    }
}

/// How a snapshot waits for a web page. A browser builds the elements of
/// a page only once something asks for them, so the first read of its
/// window asks and finds the browser's own frame without the page.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Web {
    /// The most times one snapshot reads a browser's window while no page
    /// is in what it read. 1 reads once and never again. At least 1, at
    /// most `PAGE_READS_MOST`.
    pub page_reads: u32,
    /// How long a snapshot waits before each of those further reads, in
    /// milliseconds. 0 reads again at once. The pauses of one snapshot, one
    /// fewer than its reads, may together take no longer than
    /// `limits.request_millis`.
    pub page_pause_millis: u32,
}

/// The most reads `web.page_reads` may ask for. Each read is a request for
/// a window's whole tree, which may itself take `limits.request_millis`,
/// and nothing looks at the stop key between two of them. More reads buy no
/// longer wait for a page, which the bound on the pauses caps, only shorter
/// pauses: 20 is over three times the default, and what
/// `limits.change_looks` may ask for.
const PAGE_READS_MOST: u32 = 20;

impl Default for Web {
    fn default() -> Self {
        Self {
            page_reads: 6,
            page_pause_millis: 50,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Safety {
    /// Words or phrases that make a control risky to press, beside the
    /// fixed ones for sending, paying and deleting, which always count.
    pub risk_words: Vec<String>,
    /// Shortcuts that need approval, beside the fixed ones.
    pub risk_keys: Vec<String>,
    /// Address schemes `open` may use without approval, for an address that
    /// names a host, as `https://example.com` does, or one mailbox after
    /// `mailto:`; any other address is asked about. Each a letter, then one
    /// or more of letters, digits, `+`, `-`, `.`. None asks about all.
    pub open_schemes: Vec<String>,
    /// How long the question to the person at the machine waits for an
    /// answer, in milliseconds, before it counts as a no. At least 1.
    pub confirm_millis: u32,
    /// The most characters that question shows of each text that came from
    /// the caller or the screen: the command, an element's name, the
    /// reason. At least the length of the gate's longest reason: 221, and 2
    /// more for each character a risk word of the file has beyond 11.
    pub confirm_chars: usize,
    /// The key the person at the machine presses to stop a session for
    /// good: one key as a `key` line names it, with no modifier. A letter,
    /// a digit, a named key, or `f1` to `f12`.
    pub stop_key: String,
    /// How many presses of `stop_key` stop the session. At least 1, at most
    /// 5.
    pub stop_presses: u8,
    /// The longest time from the first of those presses to the last, in
    /// milliseconds. At least 1, and 200 for each press after the first.
    pub stop_millis: u32,
    /// How long after offhand itself posts `stop_key`, in drive mode, a
    /// press of that key still counts as offhand's own and not the
    /// person's, in milliseconds. At least 1, at most 1000.
    pub stop_settle_millis: u32,
    /// How long drive mode sleeps after each event of `stop_key` that
    /// offhand itself posts, in milliseconds, so that the key stays down,
    /// and then up, long enough for the platform's watch to report each of
    /// those presses as one. It must be longer than the time between two
    /// looks of that watch, which is 10 ms on Windows. At least 20, at most
    /// 1000.
    pub stop_pace_millis: u32,
}

impl Safety {
    /// `stop_key` as a key. An error names the setting.
    pub fn watched_key(&self) -> Result<Key, Error> {
        let invalid = |why: &str| {
            Error::new(
                ErrorCode::InvalidConfig,
                format!("safety.stop_key `{}` {why}", self.stop_key),
            )
        };
        let combo = KeyCombo::parse(&self.stop_key)
            .map_err(|error| invalid(&format!("is not a key: {}", error.message)))?;
        if combo.modifiers.is_empty() {
            Ok(combo.key)
        } else {
            Err(invalid("must be one key with no modifier"))
        }
    }
}

impl Default for Safety {
    fn default() -> Self {
        Self {
            risk_words: built_in::DEFAULT_WORDS.map(str::to_owned).to_vec(),
            risk_keys: built_in::DEFAULT_KEYS.map(str::to_owned).to_vec(),
            open_schemes: ["http", "https"].map(str::to_owned).to_vec(),
            confirm_millis: 30_000,
            confirm_chars: 300,
            stop_key: "esc".to_owned(),
            stop_presses: 2,
            stop_millis: 600,
            stop_settle_millis: 100,
            stop_pace_millis: 30,
        }
    }
}

impl Config {
    /// Reads and checks a config file, so a bad value fails here with the
    /// file's name instead of later.
    pub fn from_toml(text: &str) -> Result<Self, Error> {
        let config: Self = toml::from_str(text)
            .map_err(|error| Error::new(ErrorCode::InvalidConfig, error.to_string().trim_end()))?;
        match config.default_mode {
            Mode::DryRun | Mode::Background => {}
            Mode::Drive => {
                return Err(Error::new(
                    ErrorCode::InvalidConfig,
                    "default_mode cannot be drive; drive is chosen per run with --mode drive",
                ));
            }
        }
        let (limits, safety) = (&config.limits, &config.safety);
        for (key, zero) in [
            ("actions.scroll_amount", config.actions.scroll_amount == 0),
            ("limits.batch_lines", limits.batch_lines == 0),
            ("limits.stdin_bytes", limits.stdin_bytes == 0),
            ("limits.snapshot_elements", limits.snapshot_elements == 0),
            (
                "limits.snapshot_text_chars",
                limits.snapshot_text_chars == 0,
            ),
            ("limits.wait_millis", limits.wait_millis == 0),
            ("limits.key_repeats", limits.key_repeats == 0),
            ("limits.type_chars", limits.type_chars == 0),
            ("limits.set_chars", limits.set_chars == 0),
            ("limits.scroll_steps", limits.scroll_steps == 0),
            ("limits.session_lines", limits.session_lines == 0),
            ("limits.request_millis", limits.request_millis == 0),
            ("safety.confirm_millis", safety.confirm_millis == 0),
            ("safety.confirm_chars", safety.confirm_chars == 0),
            ("safety.stop_presses", safety.stop_presses == 0),
            ("safety.stop_millis", safety.stop_millis == 0),
            ("safety.stop_settle_millis", safety.stop_settle_millis == 0),
            ("safety.stop_pace_millis", safety.stop_pace_millis == 0),
            ("screenshot.side_pixels", config.screenshot.side_pixels == 0),
            ("web.page_reads", config.web.page_reads == 0),
        ] {
            if zero {
                return Err(Error::new(
                    ErrorCode::InvalidConfig,
                    format!("{key} must be at least 1"),
                ));
            }
        }
        if limits.stdin_bytes > STDIN_BYTES_MOST {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                format!("limits.stdin_bytes must be at most {STDIN_BYTES_MOST}"),
            ));
        }
        if limits.change_looks > CHANGE_LOOKS_MOST {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                format!("limits.change_looks must be at most {CHANGE_LOOKS_MOST}"),
            ));
        }
        // What the looks after one batch may pause in all: no longer than
        // one `wait` line of that batch may.
        let pauses = u64::from(limits.change_looks.saturating_sub(1))
            * u64::from(limits.change_pause_millis);
        if pauses > u64::from(limits.wait_millis) {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                format!(
                    "limits.change_looks and limits.change_pause_millis make a batch pause \
                     {pauses} ms between its looks, longer than the {} ms of \
                     limits.wait_millis; lower one of the two, or raise limits.wait_millis",
                    limits.wait_millis
                ),
            ));
        }
        let web = &config.web;
        if web.page_reads > PAGE_READS_MOST {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                format!("web.page_reads must be at most {PAGE_READS_MOST}"),
            ));
        }
        // What one snapshot may pause in all while it waits for a page, with
        // no look at the stop key: no longer than one request may take.
        let pauses = u64::from(web.page_reads.saturating_sub(1)) * u64::from(web.page_pause_millis);
        if pauses > u64::from(limits.request_millis) {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                format!(
                    "web.page_reads and web.page_pause_millis make a snapshot pause {pauses} ms \
                     between its reads, longer than the {} ms of limits.request_millis; lower \
                     one of the two, or raise limits.request_millis",
                    limits.request_millis
                ),
            ));
        }
        config.drive.check()?;
        config.harness.check()?;
        config.run.check()?;
        config.timing.check()?;
        config.watch.check()?;
        floor::check(&config.safety, &config.risk_rules()?)?;
        config.safety.watched_key()?;
        Ok(config)
    }

    /// The gate's risk rules: the built-in words and shortcuts, and after
    /// them those `[safety]` adds.
    pub fn risk_rules(&self) -> Result<RiskRules, Error> {
        let safety = &self.safety;
        RiskRules::new(
            &built_in::with(&built_in::FIXED_WORDS, &safety.risk_words),
            &built_in::with(&built_in::FIXED_KEYS, &safety.risk_keys),
            &safety.open_schemes,
        )
    }
}
