use super::*;

impl<'a> Page<'a> {
    pub(super) fn direct_file_settings(self) -> Vec<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        vec![form::note(
            theme,
            "Downloads go to the platform Downloads folder. Only Discord CDN hosts are accepted and no code is run.",
        )]
    }
}
