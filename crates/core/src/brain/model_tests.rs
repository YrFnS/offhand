use super::model::Turn;

#[test]
fn a_turn_as_one_text_holds_the_task_the_answer_and_the_window_last() {
    let mut turn = Turn {
        instructions: "the rules",
        task: "tick the box",
        earlier: "",
        answer: "",
        screen: "#1 window \"Options\"\n#2 checkbox \"Wrap\" toggle\n",
        picture: None,
    };
    // The first turn has no last reply, and the rules are not in the text.
    assert_eq!(
        turn.message(),
        "The task:\ntick the box\n\nThe window as it reads now:\n#1 window \"Options\"\n\
         #2 checkbox \"Wrap\" toggle\n"
    );
    turn.answer = "1 of your 1 lines ran";
    assert_eq!(
        turn.message(),
        "The task:\ntick the box\n\nWhat became of your last reply:\n1 of your 1 lines ran\n\n\
         The window as it reads now:\n#1 window \"Options\"\n#2 checkbox \"Wrap\" toggle\n"
    );
}
