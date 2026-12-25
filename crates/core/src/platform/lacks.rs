//! What a platform says of a method of `Platform` that it does not have.

/// The methods of `Platform` named, each as a platform has it that cannot do
/// it: `lacks!(capture, apps);` in the `impl`. The trait makes every platform
/// have them, so one that lacks one shows it here, in its own code. Of
/// `person_input` that means that core pauses for nobody.
#[macro_export]
macro_rules! lacks {
    (@capture) => {
        fn capture(
            &mut self,
            _: $crate::platform::CaptureTarget,
        ) -> Result<$crate::platform::Captured, $crate::error::Error> {
            $crate::platform::cannot("take a picture of the screen")
        }
    };
    (@apps) => {
        fn apps(&mut self) -> Result<Vec<$crate::platform::App>, $crate::error::Error> {
            $crate::platform::cannot("list the running apps")
        }
    };
    (@displays) => {
        fn displays(&mut self) -> Result<Vec<$crate::platform::Display>, $crate::error::Error> {
            $crate::platform::cannot("list the displays")
        }
    };
    (@open) => {
        fn open(
            &mut self,
            _: &$crate::platform::OpenTarget,
            _: usize,
        ) -> Result<(), $crate::error::Error> {
            $crate::platform::cannot("open apps, folders or addresses")
        }
    };
    (@person_input) => {
        fn person_input(
            &mut self,
            _: $crate::platform::PersonWatch,
        ) -> Result<Option<$crate::platform::PersonInput>, $crate::error::Error> {
            Ok(None)
        }
    };
    ($($method:ident),+ $(,)?) => {
        $($crate::lacks!(@$method);)+
    };
}
