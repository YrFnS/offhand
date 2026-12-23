fn main() {
    // The names of the elements, by which the tests find a button, stay out
    // of what is released.
    let named = std::env::var("PROFILE").is_ok_and(|profile| profile == "debug");
    let config = slint_build::CompilerConfiguration::new()
        // The edition of the Slint language, which later versions keep reading.
        .with_edition((1, 19))
        .with_debug_info(named);
    slint_build::compile_with_config("ui/panel.slint", config).expect("ui/panel.slint compiles");
}
