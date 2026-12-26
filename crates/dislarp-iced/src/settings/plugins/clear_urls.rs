use super::*;

impl<'a> Page<'a> {
    pub(super) fn clear_urls_settings(self) -> Vec<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        vec![form::note(
            theme,
            "Tracking parameters are removed from links before they open. It keeps no history and needs no account.",
        )]
    }
}
