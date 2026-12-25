//! The line of `offhand doctor` on Linux that is about pictures.

use super::listing::Acting;
use super::listing_tests::{acting, capable, report};

#[test]
fn pictures_that_cannot_be_taken_are_a_problem_and_no_compositing_manager_is_none() {
    let says = |pictures: Result<bool, String>| {
        let found = Acting {
            pictures,
            ..capable()
        };
        let data = report(&acting(found)).to_json();
        let mut checks = data["checks"].as_array().unwrap().iter();
        let line = checks.find(|check| check["name"] == "screenshots");
        let line = line.unwrap();
        (line["status"].clone(), line.to_string())
    };
    let (status, line) = says(Err("this one is kept in 4 bits".to_owned()));
    assert!(
        status == "problem" && line.contains("kept in 4 bits"),
        "{line}"
    );
    let (status, line) = says(Ok(false));
    assert!(
        status == "ok" && line.contains("no compositing manager runs"),
        "{line}"
    );
}
