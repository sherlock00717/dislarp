use super::*;

impl<'a> Page<'a> {
    pub(super) fn staff_tag_settings(self) -> Vec<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        let settings = dislarp_core::staff_tag::settings();
        let mut parts: Vec<Element<'a, Message>> = vec![form::heading(theme, "General")];
        for (setting, label) in [
            ("general.use_crown", "Use the crown"),
            ("general.use_role_color", "Use the role colour"),
            ("general.use_black_font", "Use the black font"),
            ("general.ignore_bots", "Ignore bots"),
            ("general.ignore_myself", "Ignore myself"),
        ] {
            let value = match setting {
                "general.use_crown" => settings.general.use_crown,
                "general.use_role_color" => settings.general.use_role_color,
                "general.use_black_font" => settings.general.use_black_font,
                "general.ignore_bots" => settings.general.ignore_bots,
                _ => settings.general.ignore_myself,
            };
            parts.push(
                switch(
                    label.to_string(),
                    value,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::PluginSetting(
                            "staff-tag".to_string(),
                            setting.to_string(),
                            (!value).to_string(),
                        ),
                    ))),
                )
                .view(self.cx.look),
            );
        }
        parts.push(form::heading(theme, "Tag types"));
        for (setting, label) in [
            ("tag_types.owners", "Owner"),
            ("tag_types.group_owners", "Group owner"),
            ("tag_types.thread_creators", "Thread creator"),
            ("tag_types.forum_creators", "Forum creator"),
            ("tag_types.admins", "Admin"),
            ("tag_types.management_g", "Management (guild)"),
            ("tag_types.management_c", "Management (channel)"),
            ("tag_types.management_t", "Management (thread)"),
            ("tag_types.management_e", "Management (event)"),
            ("tag_types.management_r", "Management (Roles)"),
            ("tag_types.management_u", "Management (Ban/Kick)"),
            ("tag_types.management_v", "Management (voice)"),
            ("tag_types.management_m", "Management (Messages)"),
        ] {
            let value = match setting {
                "tag_types.owners" => settings.tag_types.owners,
                "tag_types.group_owners" => settings.tag_types.group_owners,
                "tag_types.thread_creators" => settings.tag_types.thread_creators,
                "tag_types.forum_creators" => settings.tag_types.forum_creators,
                "tag_types.admins" => settings.tag_types.admins,
                "tag_types.management_g" => settings.tag_types.management_g,
                "tag_types.management_c" => settings.tag_types.management_c,
                "tag_types.management_t" => settings.tag_types.management_t,
                "tag_types.management_e" => settings.tag_types.management_e,
                "tag_types.management_r" => settings.tag_types.management_r,
                "tag_types.management_u" => settings.tag_types.management_u,
                "tag_types.management_v" => settings.tag_types.management_v,
                _ => settings.tag_types.management_m,
            };
            parts.push(
                switch(
                    label.to_string(),
                    value,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::PluginSetting(
                            "staff-tag".to_string(),
                            setting.to_string(),
                            (!value).to_string(),
                        ),
                    ))),
                )
                .view(self.cx.look),
            );
        }
        parts.push(form::heading(theme, "Show on"));
        for (setting, label) in [
            ("tag_places.chat", "Chat"),
            ("tag_places.member_list", "Member list"),
            ("tag_places.voice_list", "Voice list"),
            ("tag_places.user_popout", "User popout"),
            ("tag_places.user_profile", "User profile"),
        ] {
            let value = match setting {
                "tag_places.chat" => settings.tag_places.chat,
                "tag_places.member_list" => settings.tag_places.member_list,
                "tag_places.voice_list" => settings.tag_places.voice_list,
                "tag_places.user_popout" => settings.tag_places.user_popout,
                _ => settings.tag_places.user_profile,
            };
            parts.push(
                switch(
                    label.to_string(),
                    value,
                    Some(crate::app::settings(SettingsEvent::Plugins(
                        Event::PluginSetting(
                            "staff-tag".to_string(),
                            setting.to_string(),
                            (!value).to_string(),
                        ),
                    ))),
                )
                .view(self.cx.look),
            );
        }
        parts.push(form::heading(theme, "Custom titles"));
        for (setting, label) in [
            ("custom_titles.owner", "Owner"),
            ("custom_titles.group_owner", "Group Owner"),
            ("custom_titles.forum_creator", "Forum Creator"),
            ("custom_titles.thread_creator", "Thread Creator"),
            ("custom_titles.admin", "Admin"),
            ("custom_titles.management", "Management"),
        ] {
            let value = match setting {
                "custom_titles.owner" => settings.custom_titles.owner.clone(),
                "custom_titles.group_owner" => settings.custom_titles.group_owner.clone(),
                "custom_titles.forum_creator" => settings.custom_titles.forum_creator.clone(),
                "custom_titles.thread_creator" => settings.custom_titles.thread_creator.clone(),
                "custom_titles.admin" => settings.custom_titles.admin.clone(),
                _ => settings.custom_titles.management.clone(),
            };
            let setting = setting.to_string();
            parts.push(
                plugin_field(
                    theme,
                    format!("plugin-staff-title-{setting}"),
                    &format!("Custom title for {label}"),
                    &value,
                )
                .on_input(move |value| {
                    crate::app::settings(SettingsEvent::Plugins(Event::PluginSetting(
                        "staff-tag".to_string(),
                        setting.clone(),
                        value,
                    )))
                })
                .into(),
            );
        }
        parts
    }
}
