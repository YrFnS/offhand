//! What a platform on the agent's own desktop does with its watch window.

use offhand_core::config::Watch;
use offhand_core::error::{Error, ErrorCode};

use super::View;
use crate::platform::WindowsPlatform;

impl WindowsPlatform {
    /// Shows the agent's own desktop to the person, in a watch window on
    /// theirs that is never activated, until the platform is dropped. It
    /// is `unsupported` for a platform on the person's desktop and `io`
    /// when Windows will not make the window; the platform works on
    /// either way.
    pub fn show_own_desktop(&mut self, watch: &Watch) -> Result<(), Error> {
        let Some(own) = &mut self.own else {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "this session works on the person's desktop, which they see already",
            ));
        };
        // One at a time: the earlier one ends before the next is made.
        own.view = None;
        own.view = Some(View::start(own, watch)?);
        Ok(())
    }

    /// `Platform::shown_to_person`: whether the watch window shows the
    /// person the agent's own desktop at this moment. No on the person's
    /// desktop and before `show_own_desktop`.
    pub(crate) fn person_is_shown(&self) -> bool {
        let view = self.own.as_ref().and_then(|own| own.view.as_ref());
        view.is_some_and(View::shown)
    }
}
