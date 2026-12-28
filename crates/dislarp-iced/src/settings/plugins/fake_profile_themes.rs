use super::*;
use crate::widgets::{ColourPad, Hsv, hsv_rgb, rgb_hsv};

/// The open Fake Profile Themes color picker's code field, sharing the theme
/// editor's id so only the one picker on screen has it.
const PICKER_CODE: &str = crate::settings::appearance::COLOUR_CODE;

/// Encodes the two hex fields as 3y3, or says why they can't be copied.
/// Blank and invalid text is refused instead of silently becoming black.
pub(super) fn encode_fields(primary: &str, accent: &str) -> Result<String, &'static str> {
    let parse = |text: &str| dislarp_core::application::parse_colour(text).ok().flatten();
    let (Some(top), Some(bottom)) = (parse(primary), parse(accent)) else {
        return Err("Enter a valid hex color for Primary and Accent before copying 3y3.");
    };
    Ok(dislarp_core::plugins::fake_profile_themes::encode([
        top, bottom,
    ]))
}

/// The HSV a picker opens on: the field's colour, or black while it isn't one.
pub(super) fn picker_hsv(text: &str) -> Hsv {
    rgb_hsv(
        dislarp_core::application::parse_colour(text)
            .ok()
            .flatten()
            .unwrap_or(0),
    )
}

/// The hex text a pad press writes into its field.
pub(super) fn picked_hex(hsv: Hsv) -> String {
    format!("#{:06x}", hsv_rgb(hsv))
}

impl<'a> Page<'a> {
    pub(super) fn fake_profile_themes_settings(self) -> Vec<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        let settings = dislarp_core::plugins::fake_profile_themes::settings();
        let mut parts: Vec<Element<'a, Message>> = vec![
            // Upstream's `nitroFirst` select, with its exact two choices.
            controls::choices(
                theme,
                &["Nitro colors", "Fake colors"],
                usize::from(!settings.nitro_first),
                move |index| {
                    crate::app::settings(SettingsEvent::Plugins(Event::PluginSetting(
                        "fake-profile-themes".to_string(),
                        "nitro_first".to_string(),
                        (index == 0).to_string(),
                    )))
                },
            ),
            form::note(theme, "Default color source if both are present."),
            form::note(
                theme,
                "After enabling this plugin, you will see custom colors in the profiles of other people using compatible plugins. To set your own profile theme colors: use the color pickers below, click Copy 3y3, then paste the invisible text anywhere in your bio.",
            ),
            form::heading(theme, "Color pickers"),
        ];
        let parsed = |text: &str| dislarp_core::application::parse_colour(text);
        let primary_result = parsed(&self.s.fake_theme_primary);
        let accent_result = parsed(&self.s.fake_theme_accent);
        let primary_colour = primary_result.as_ref().ok().and_then(|color| *color);
        let accent_colour = accent_result.as_ref().ok().and_then(|color| *color);
        let primary = primary_colour.unwrap_or(0);
        let accent = accent_colour.unwrap_or(0);
        let picker = self.s.fake_theme_picker.as_deref();
        parts.push(colour_picker_row(
            theme,
            "Primary",
            "primary",
            &self.s.fake_theme_primary,
            primary,
            primary_colour.is_none(),
            picker == Some("primary"),
            self.s.fake_theme_hsv,
        ));
        parts.push(colour_picker_row(
            theme,
            "Accent",
            "accent",
            &self.s.fake_theme_accent,
            accent,
            accent_colour.is_none(),
            picker == Some("accent"),
            self.s.fake_theme_hsv,
        ));
        let copy = crate::app::settings(SettingsEvent::Plugins(Event::FakeThemeCopy));
        parts.push(controls::action(theme, "Copy 3y3", controls::Kind::Plain, Some(copy)).into());

        // Upstream renders Discord's profile modal as a live preview; show
        // the same gradient from the chosen primary to accent colour.
        let mut linear = iced::gradient::Linear::new(iced::Radians(std::f32::consts::FRAC_PI_2));
        linear = linear
            .add_stop(0.0, crate::style::hex(primary))
            .add_stop(1.0, crate::style::hex(accent));
        let gradient = iced::Background::Gradient(iced::Gradient::Linear(linear));
        parts.push(form::heading(theme, "Preview"));
        parts.push(
            container(Space::new())
                .width(Length::Fill)
                .height(72)
                .style(move |_| iced::widget::container::Style {
                    background: Some(gradient),
                    border: iced::Border::default().rounded(8.0),
                    ..Default::default()
                })
                .into(),
        );
        parts
    }
}

/// One Fake Profile Themes color row with its swatch opening the ColourPad
/// card that writes the chosen color back to that field.
#[allow(
    clippy::too_many_arguments,
    reason = "one colour row's fields and state"
)]
fn colour_picker_row<'a>(
    theme: &'a crate::theme::Theme,
    name: &'a str,
    slot: &'static str,
    text: &'a str,
    colour: u32,
    wrong: bool,
    open: bool,
    hsv: Hsv,
) -> Element<'a, Message> {
    let card = open.then(|| {
        let mut code = form::field(theme, PICKER_CODE, "#rrggbb", text)
            .on_input(move |value| {
                crate::app::settings(SettingsEvent::Plugins(Event::FakeThemeColour(
                    slot.to_string(),
                    value,
                )))
            })
            .on_submit(crate::app::settings(SettingsEvent::Plugins(
                Event::FakeThemePicker(None),
            )));
        if wrong {
            code = code.style(controls::field_style(
                theme,
                iced::Color {
                    a: 0.16,
                    ..theme.danger
                },
                true,
            ));
        }
        form::colour_card(
            theme,
            ColourPad::new(hsv, move |hsv| {
                crate::app::settings(SettingsEvent::Plugins(Event::FakeThemeHsv(hsv)))
            }),
            code,
        )
    });
    form::colour_row(
        theme,
        name,
        crate::style::hex(colour),
        text,
        wrong,
        move |value| {
            crate::app::settings(SettingsEvent::Plugins(Event::FakeThemeColour(
                slot.to_string(),
                value,
            )))
        },
    )
    .picker(
        open,
        crate::app::settings(SettingsEvent::Plugins(Event::FakeThemePicker(Some(
            slot.to_string(),
        )))),
        card,
        crate::app::settings(SettingsEvent::Plugins(Event::FakeThemePicker(None))),
    )
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_fields_uses_both_colors() {
        assert_eq!(
            encode_fields("#112233", "abc").unwrap(),
            dislarp_core::plugins::fake_profile_themes::encode([0x112233, 0xaabbcc])
        );
    }

    #[test]
    fn copy_refuses_blank_and_invalid_fields() {
        for (primary, accent) in [
            ("", "#112233"),
            ("#112233", ""),
            ("#12", "#112233"),
            ("#112233", "not-a-color"),
        ] {
            assert!(
                encode_fields(primary, accent).is_err(),
                "{primary:?}, {accent:?} must not copy as black"
            );
        }
        assert!(encode_fields("   ", "#112233").is_err());
    }

    #[test]
    fn picker_seeds_hsv_and_writes_picked_hex() {
        assert_eq!(picker_hsv("#ff0000"), [0.0, 1.0, 1.0]);
        assert_eq!(picker_hsv(""), [0.0, 0.0, 0.0]);
        assert_eq!(picked_hex([240.0, 1.0, 0.5]), "#000080");
    }
}
