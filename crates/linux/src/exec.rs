//! The command line of a `.desktop` file's `Exec` key, read as the Desktop
//! Entry specification says ("The Exec key") and turned into the words of
//! a program and its arguments, which are run as they are: no shell ever
//! reads them, so a line that needs one is refused rather than guessed at.

/// One argument as the line writes it, before its field codes are filled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Word {
    /// `%F` or `%U` alone: the files or addresses given, each as one
    /// argument.
    Many(Takes),
    /// `%i` alone: `--icon` and the icon, or nothing without one.
    Icon,
    /// Any other argument: its parts, joined into one argument.
    Parts(Vec<Part>),
}

/// A piece of one argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Part {
    Text(String),
    /// `%f` or `%u`: the one file or address given.
    One(Takes),
    /// `%c`: the app's name.
    Name,
    /// `%k`: where the `.desktop` file is.
    Location,
}

/// What a command line takes in its `%f`, `%F`, `%u` or `%U`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Takes {
    /// `%f` or `%F`: paths of local files, folders among them.
    Files,
    /// `%u` or `%U`: addresses, or paths of local files.
    Addresses,
}

/// The characters that, outside quotes, would mean something to a shell:
/// the specification's reserved characters, less the space and the tab that
/// part arguments and the `"` that opens a quote.
const RESERVED: &str = "'\\><~|&;$*?#()`";

/// The words of `line`, the `Exec` value with its string escapes undone, or
/// why it cannot be read without a shell.
///
/// Arguments are parted by spaces, tabs and line breaks. A `"` opens a
/// quote that runs to the next `"` that no `\` escapes; in it a space is
/// part of the argument, and `\"`, `` \` ``, `\$` and `\\` are those
/// characters. A field code is `%` and a letter: the deprecated `%d`, `%D`,
/// `%n`, `%N`, `%v` and `%m` are dropped, `%%` is a `%`, and any letter the
/// specification does not list makes the line one that "must not be
/// processed". A field code in quotes is refused, its result there being
/// "undefined", and so are `%F`, `%U` and `%i` in a longer argument, more
/// than one of `%f`, `%u`, `%F` and `%U`, and a reserved character outside
/// quotes, which only a shell would read.
pub(crate) fn split(line: &str) -> Result<Vec<Word>, String> {
    let mut words = Vec::new();
    let mut parts: Vec<Part> = Vec::new();
    // Whether an argument has begun: `""` is an empty argument.
    let mut begun = false;
    let mut files = 0;
    let mut chars = line.chars().peekable();
    let push_text = |parts: &mut Vec<Part>, c: char| match parts.last_mut() {
        Some(Part::Text(text)) => text.push(c),
        _ => parts.push(Part::Text(c.to_string())),
    };
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' | '\n' => {
                if begun {
                    words.push(Word::Parts(std::mem::take(&mut parts)));
                    begun = false;
                }
            }
            '"' => {
                begun = true;
                loop {
                    match chars.next() {
                        None => return Err("a quote is not closed".to_owned()),
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(escaped @ ('"' | '`' | '$' | '\\')) => {
                                push_text(&mut parts, escaped)
                            }
                            _ => {
                                return Err(
                                    "a `\\` in quotes escapes no `\"`, `` ` ``, `$` or `\\`"
                                        .to_owned(),
                                );
                            }
                        },
                        Some('`' | '$') => {
                            return Err("a `` ` `` or `$` in quotes is not escaped".to_owned());
                        }
                        Some('%') if chars.peek() == Some(&'%') => {
                            chars.next();
                            push_text(&mut parts, '%');
                        }
                        Some('%') => return Err("a field code stands in quotes".to_owned()),
                        Some(other) => push_text(&mut parts, other),
                    }
                }
            }
            '%' => {
                let code = chars.next().ok_or("a `%` ends the line")?;
                let was_begun = begun;
                begun = true;
                let part = match code {
                    '%' => {
                        push_text(&mut parts, '%');
                        continue;
                    }
                    'f' | 'u' => {
                        files += 1;
                        Part::One(takes(code))
                    }
                    'F' | 'U' | 'i' => {
                        files += usize::from(code != 'i');
                        alone(was_begun, chars.peek())?;
                        begun = false;
                        let many = Word::Many(takes(code.to_ascii_lowercase()));
                        words.push(if code == 'i' { Word::Icon } else { many });
                        continue;
                    }
                    'c' => Part::Name,
                    'k' => Part::Location,
                    // Deprecated: removed, and an argument of them alone
                    // is no argument.
                    'd' | 'D' | 'n' | 'N' | 'v' | 'm' => {
                        begun = was_begun;
                        continue;
                    }
                    other => return Err(format!("`%{other}` is no field code")),
                };
                parts.push(part);
            }
            _ if RESERVED.contains(c) => {
                return Err(format!(
                    "`{c}` stands outside quotes, where only a shell reads it"
                ));
            }
            _ => {
                begun = true;
                push_text(&mut parts, c);
            }
        }
    }
    if begun {
        words.push(Word::Parts(parts));
    }
    if files > 1 {
        return Err("it takes files or addresses in more than one place".to_owned());
    }
    match words.first() {
        Some(Word::Parts(first)) if matches!(first[..], [Part::Text(_)]) => Ok(words),
        _ => Err("it does not start with a program".to_owned()),
    }
}

/// What the field code `%f` or `%u` takes.
fn takes(code: char) -> Takes {
    if code == 'f' {
        Takes::Files
    } else {
        Takes::Addresses
    }
}

/// Fails unless a `%F`, `%U` or `%i` stands alone: no argument `begun`
/// before it, and the end of the line or a space after it.
fn alone(begun: bool, next: Option<&char>) -> Result<(), String> {
    let ends = next.is_none_or(|c| matches!(c, ' ' | '\t' | '\n'));
    if !begun && ends {
        Ok(())
    } else {
        Err("`%F`, `%U` or `%i` is part of a longer argument".to_owned())
    }
}

/// What fills the field codes of one launch.
#[derive(Debug, Clone, Default)]
pub(crate) struct Fill<'a> {
    /// The file or address given, if any.
    pub(crate) given: Option<&'a str>,
    pub(crate) name: &'a str,
    pub(crate) icon: Option<&'a str>,
    pub(crate) location: &'a str,
}

/// What `words` take, or nothing when they take no file or address: a
/// line holds at most one field code that takes one.
pub(crate) fn taken(words: &[Word]) -> Option<Takes> {
    let one = |part: &Part| match part {
        Part::One(takes) => Some(*takes),
        Part::Text(_) | Part::Name | Part::Location => None,
    };
    words.iter().find_map(|word| match word {
        Word::Many(takes) => Some(*takes),
        Word::Icon => None,
        Word::Parts(parts) => parts.iter().find_map(one),
    })
}

/// The arguments of `words` that no field code is part of.
pub(crate) fn plain(words: &[Word]) -> impl Iterator<Item = &str> {
    words.iter().filter_map(|word| match word {
        Word::Parts(parts) => match &parts[..] {
            [Part::Text(text)] => Some(text.as_str()),
            _ => None,
        },
        Word::Many(_) | Word::Icon => None,
    })
}

/// The program and its arguments: `words` with their field codes filled
/// from `fill`. Each argument stays one argument, whatever it holds. A
/// `%f` or `%u` with nothing given drops its argument, and `%F` and `%U`
/// give nothing then.
pub(crate) fn expand(words: &[Word], fill: &Fill) -> Vec<String> {
    let mut args = Vec::new();
    for word in words {
        match word {
            Word::Many(_) => args.extend(fill.given.map(str::to_owned)),
            Word::Icon => {
                if let Some(icon) = fill.icon.filter(|icon| !icon.is_empty()) {
                    args.push("--icon".to_owned());
                    args.push(icon.to_owned());
                }
            }
            Word::Parts(parts) => {
                let needs_given = parts.iter().any(|part| matches!(part, Part::One(_)));
                if needs_given && fill.given.is_none() {
                    continue;
                }
                let mut arg = String::new();
                for part in parts {
                    match part {
                        Part::Text(text) => arg.push_str(text),
                        Part::One(_) => arg.push_str(fill.given.unwrap_or_default()),
                        Part::Name => arg.push_str(fill.name),
                        Part::Location => arg.push_str(fill.location),
                    }
                }
                args.push(arg);
            }
        }
    }
    args
}
