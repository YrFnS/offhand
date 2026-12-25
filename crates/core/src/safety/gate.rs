//! Decides whether one command may run without asking a person.

use super::card::secret_field;
use super::rules::RiskRules;
use crate::actions::{Clip, Command, Hold, Key, KeyCombo, KeyPress, Name, NamedKey, Target};
use crate::perception::{Capabilities, Element, Role, State};
use crate::text::{printable, quote_shown};

/// The most characters of a control's label a reason repeats.
const LABEL_CHARS: usize = 60;

/// What the gate says about one command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    /// A person at the machine must approve; the text says why.
    Confirm(String),
}

/// Judges `command`. `element` is the element the command acts on: its
/// target, which for a drag is where it starts and for a point is the
/// element at that point, or the focused element for `type` and `key`.
/// `end` is the element a drag ends on. Each is None when it is not known.
/// A drag is judged at both ends, whatever the first one says, and a
/// reason to ask about it says what is at each.
pub fn check(
    command: &Command,
    element: Option<&Element>,
    end: Option<&Element>,
    rules: &RiskRules,
) -> Decision {
    let reason = match command {
        // A session gives the element a number first. A dry run with no
        // screen does not, and judges what the line itself says of it.
        Command::Named(named) => {
            let [on, last] = named.names();
            let (on, last) = (on.as_ref().map(called), last.as_ref().map(called));
            let (element, end) = (element.or(on.as_ref()), end.or(last.as_ref()));
            return check(named.line(), element, end, rules);
        }
        Command::Confirm { question } => Some(printable(question)),
        // A button that a `hold` line has down goes up where the pointer is,
        // so each place it moves to is judged as a press there.
        Command::Click { target, .. }
        | Command::Move {
            target,
            drops: true,
        }
        | Command::Hold {
            what: Hold::Mouse { target, .. },
        } => press(*target, element, rules),
        Command::Hold {
            what: Hold::Key(combo),
        } => risky_keys(&[held(*combo)], element, rules),
        Command::Drag { from, to } => drag((*from, element), (*to, end), rules),
        Command::Type { text } => element.and_then(|element| risky_typing(text, element, rules)),
        Command::Set { value, .. } => element.and_then(|element| {
            // Where only the keyboard writes the field, `set` types.
            let secret = if element.capabilities.typed {
                types_into(element)
            } else {
                secret_field(element).map(|field| format!("sets {field}"))
            };
            let chosen = || chosen(value, element, rules);
            secret
                .or_else(chosen)
                .or_else(|| typed(value, element, rules))
        }),
        // What these do to the element, a press on it does as well.
        Command::State { element: id, .. } => press(Target::Element(*id), element, rules),
        Command::Key { presses } => risky_keys(presses, element, rules),
        Command::Open { what } => (!rules.opens_freely(what)).then(|| {
            format!(
                "opens `{}`, which is neither an allowed address nor an app name",
                printable(what)
            )
        }),
        // A session that put it there itself says so (`session::clipboard`).
        Command::Clipboard { does: Clip::Get } => Some(READS_CLIPBOARD.to_owned()),
        // What it changes is put back, and a paste of it is a key.
        Command::Clipboard {
            does: Clip::Set(_) | Clip::Clear,
        } => None,
        // A session says which app gets it (`Uploading`).
        Command::Upload { path } => Some(uploads(path)),
        // A session that knows whose app it is judges that (`Closing`).
        Command::Close { app } => Some(closes(app)),
        // A `window` line sends, deletes, pays and closes nothing, changes
        // nothing the window holds, and another of them undoes it.
        Command::Move { .. }
        | Command::Hold {
            what: Hold::Keys(_),
        }
        | Command::Release { .. }
        | Command::Scroll { .. }
        | Command::Focus { .. }
        | Command::Window { .. }
        | Command::Shape(_)
        | Command::Clear
        | Command::Wait { .. }
        | Command::WaitFor { .. } => None,
    };
    reason.map_or(Decision::Allow, Decision::Confirm)
}

const READS_CLIPBOARD: &str = "reads the text on the clipboard, which the agent did not put there: \
                               it is what you last copied, and may be a secret";

/// Whether `press` is a shortcut that puts what is selected on the clipboard.
pub fn copies(press: &KeyPress) -> bool {
    let held = press.combo.modifiers;
    let shortcut = (held.ctrl || held.meta) && !held.alt;
    match press.combo.key {
        Key::Char('c' | 'x') => shortcut,
        Key::Named(NamedKey::Insert) => shortcut && !held.shift,
        Key::Named(NamedKey::Delete) => held.shift && !held.ctrl && !held.alt && !held.meta,
        Key::Char(_) | Key::Named(_) => false,
    }
}

/// Whether `press` is a shortcut that types what is on the clipboard.
pub fn pastes(press: &KeyPress) -> bool {
    let held = press.combo.modifiers;
    match press.combo.key {
        Key::Char('v') => (held.ctrl || held.meta) && !held.alt,
        Key::Named(NamedKey::Insert) => held.shift && !held.ctrl && !held.alt,
        Key::Char(_) | Key::Named(_) => false,
    }
}

/// Why an `upload` line is asked about, always. The name of the file comes
/// before its folder, so that a long path does not cut it.
pub fn uploads(path: &str) -> String {
    let at = path.rfind(['/', '\\']).map_or(0, |at| at + 1);
    let (folder, name) = path.split_at(at);
    let shown = |text| quote_shown(text, LABEL_CHARS);
    format!("hands over the file {}, in {}", shown(name), shown(folder))
}

/// Why a `close` line is asked about, unless the session opened `app` itself.
pub fn closes(app: &str) -> String {
    let app = quote_shown(app, LABEL_CHARS);
    format!("closes every window of {app}, an app this session is not known to have opened")
}

/// An element a line calls `name` and nobody has looked up. Unless the line
/// gives a role that says otherwise it may be a list `set` chooses from.
fn called(name: &Name) -> Element {
    let role = name.role.unwrap_or(Role::Other);
    Element {
        id: 0,
        depth: 0,
        role,
        name: name.text.clone(),
        value: None,
        state: State::default(),
        bounds: None,
        capabilities: Capabilities {
            option_or_text: matches!(
                role,
                Role::ComboBox | Role::List | Role::Table | Role::Other
            ),
            ..Capabilities::default()
        },
    }
}

/// The press that a `hold` line of a key is.
const fn held(combo: KeyCombo) -> KeyPress {
    KeyPress { combo, repeat: 1 }
}

/// Why a press of a mouse button on `target` is asked about, where
/// `element` is what the screen has there.
fn press(target: Target, element: Option<&Element>, rules: &RiskRules) -> Option<String> {
    match (element, target) {
        (Some(element), Target::Element(_) | Target::Point { .. }) => risky_label(element, rules),
        // No screen was read, which only a dry run on the command line
        // does: a session reads every element a line names.
        (None, Target::Element(_)) => None,
        // A point may be the middle of a button named with a risk word.
        (None, Target::Point { x, y }) => Some(format!(
            "nothing says what is at the point {x},{y}, so a press there cannot be judged"
        )),
    }
}

/// Why a drag is asked about. It presses the button where it starts, as a
/// click does, and lets it go where it ends: what is dropped there lands
/// on that element. So each end is judged, and when either needs a yes the
/// reason names both, the one that needs none too: the person approves the
/// whole drag, and must be told where it lets go. An end that is a
/// numbered element no screen was read for is left out.
fn drag(
    start: (Target, Option<&Element>),
    end: (Target, Option<&Element>),
    rules: &RiskRules,
) -> Option<String> {
    let (starts, ends) = (press(start.0, start.1, rules), press(end.0, end.1, rules));
    if starts.is_none() && ends.is_none() {
        return None;
    }
    let harmless = |element: &Element| format!("{} matches no risk word", label(&element.name));
    let starts = starts.or_else(|| start.1.map(harmless));
    let ends = ends.or_else(|| end.1.map(harmless));
    let ends = ends.map(|ends| format!("where the drag ends, {ends}"));
    let both: Vec<String> = starts.into_iter().chain(ends).collect();
    Some(both.join("; "))
}

/// A name as a reason repeats it: in quotes that nothing in it can end,
/// and `LABEL_CHARS` characters at most, as the person is shown them. So a
/// reason is no longer, in the question too, for a name written to make it
/// long and push the risk word out of view.
fn label(name: &str) -> String {
    quote_shown(name, LABEL_CHARS)
}

fn risky_label(element: &Element, rules: &RiskRules) -> Option<String> {
    risky_name(&element.name, rules)
}

fn risky_name(name: &str, rules: &RiskRules) -> Option<String> {
    let risky = rules.risky_word(name);
    risky.map(|word| format!("{} matches the risk word `{word}`", label(name)))
}

/// On a list `set` chooses the option called `value`, as presses on the list
/// and on the option do. Each press is judged by a name, so this is by both.
/// A list that is typed into may choose the option that the text names. Text
/// put into a field, the search box of a page for one, is not judged so: it
/// presses nothing.
fn chosen(value: &str, element: &Element, rules: &RiskRules) -> Option<String> {
    let can = element.capabilities;
    let typed_list = can.typed && element.role == Role::ComboBox;
    let chooses = can.chosen || can.option_or_text || typed_list || element.lists_when_open();
    chooses
        .then(|| risky_label(element, rules).or_else(|| risky_name(value, rules)))
        .flatten()
}

/// The keys `set` presses in a field that only the keyboard writes, before
/// it types `text`: they select what the field holds, and for an empty text
/// delete it.
pub(crate) fn clears(text: &str) -> Vec<KeyPress> {
    let keys: &[&str] = if text.is_empty() {
        &["ctrl+a", "delete"]
    } else {
        &["ctrl+a"]
    };
    let press = |key: &&str| KeyPress::parse(key).expect("both are keys of the grammar");
    keys.iter().map(press).collect()
}

/// On a field that only the keyboard writes, `set` is a `key` and a `type`
/// line in one, so it is judged as both.
fn typed(text: &str, element: &Element, rules: &RiskRules) -> Option<String> {
    if !element.capabilities.typed {
        return None;
    }
    let keys = risky_keys(&clears(text), Some(element), rules);
    keys.or_else(|| risky_typing(text, element, rules))
}

/// Why text typed into `element` is asked about whatever it says, when that
/// is a field nobody is to read.
fn types_into(element: &Element) -> Option<String> {
    secret_field(element).map(|field| format!("types into {field}"))
}

/// Typed text presses the focused control when it holds a space or a new
/// line, exactly as the Space and Enter keys do.
fn risky_typing(text: &str, focused: &Element, rules: &RiskRules) -> Option<String> {
    types_into(focused).or_else(|| {
        text.contains(char::is_whitespace)
            .then(|| risky_label(focused, rules))
            .flatten()
    })
}

/// True when the key makes a character, alone or with Shift only: what
/// `type` would put into the focused field. Ctrl with Alt together is
/// AltGr on some layouts, which types one too.
pub fn types_character(press: &KeyPress) -> bool {
    let held = press.combo.modifiers;
    !held.meta
        && held.ctrl == held.alt
        && matches!(press.combo.key, Key::Char(_) | Key::Named(NamedKey::Space))
}

/// True when the keyboard may be somewhere else by the time `typed` is
/// typed, so the element that has it must be judged again before it: a
/// tab or a line break typed, or a key that makes a character after one
/// that does not.
pub fn moves_keyboard(typed: char) -> bool {
    matches!(typed, '\t' | '\n' | '\r')
}

/// True when a space typed into `element` is text. Anywhere else it may press
/// what has the keyboard, and so move the keyboard for what is typed next.
pub fn takes_spaces(element: &Element) -> bool {
    matches!(element.role, Role::TextField | Role::Document) || element.capabilities.typed
}

/// True when the press acts on the focused control, as Enter and Space do.
/// A key held with them makes no difference: which ones keep a button from
/// being pressed differs by toolkit, and Qt looks at none. Each repeat acts
/// on what has the keyboard by then, which the one before it can have moved.
pub fn activates(press: &KeyPress) -> bool {
    matches!(
        press.combo.key,
        Key::Named(NamedKey::Enter | NamedKey::Space)
    )
}

/// True when `presses[index]` makes a character, pastes or activates the
/// focused control, and the press before it can have moved the keyboard: any
/// press that is not a character key, and Space, which can press a button.
pub fn follows_a_mover(presses: &[KeyPress], index: usize) -> bool {
    let before = &presses[index.saturating_sub(1)];
    let mover = !types_character(before) || before.combo.key == Key::Named(NamedKey::Space);
    let press = &presses[index];
    index > 0 && (types_character(press) || pastes(press) || activates(press)) && mover
}

/// True when a line has a character that comes after a press that can move
/// the keyboard from `focused`, which a dry run cannot follow.
pub fn types_after_a_mover(command: &Command, focused: Option<&Element>) -> bool {
    if let Command::Type { text } = command {
        let chars: Vec<char> = text.chars().collect();
        let presses = focused.is_some_and(|element| !takes_spaces(element));
        let moves = |typed: char| moves_keyboard(typed) || (typed == ' ' && presses);
        return chars.windows(2).any(|pair| moves(pair[0]));
    }
    if let Command::Key { presses } = command {
        let again = |at: usize| presses[at].repeat > 1 && activates(&presses[at]);
        return (0..presses.len()).any(|at| again(at) || follows_a_mover(presses, at));
    }
    false
}

fn risky_keys(
    presses: &[KeyPress],
    focused: Option<&Element>,
    rules: &RiskRules,
) -> Option<String> {
    presses.iter().find_map(|press| {
        if rules.risky_key(&press.combo) {
            return Some(format!("`{}` is a risk shortcut", press.combo));
        }
        if let Some(reason) = focused
            .filter(|_| types_character(press) || pastes(press))
            .and_then(types_into)
        {
            return Some(reason);
        }
        // With a key held these are a line break and a space in a text, but
        // Enter with Ctrl or Meta sends in many apps. The role does not say
        // that a web page's field has one line, where Shift+Enter sends the
        // form.
        let held = press.combo.modifiers;
        let sends = press.combo.key == Key::Named(NamedKey::Enter) && (held.ctrl || held.meta);
        let writes = |element: &Element| {
            !held.is_empty() && !sends && matches!(element.role, Role::TextField | Role::Document)
        };
        if activates(press) {
            return focused
                .filter(|element| !writes(element))
                .and_then(|element| risky_label(element, rules));
        }
        None
    })
}
