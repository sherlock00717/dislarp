# Manual test procedure (Linux and Windows)

This file lists the checks that automated tests and a headless build cannot
prove. Use a test Discord account and a test server. Do not use a real
account you cannot risk. Record what you see for each step.

## Automated coverage before you start

The automated suite (`scripts/check`) covers:

- Background video validation: file exists, local path only, video magic,
  64 MiB size limit, disabled video is not usable, and animation play/pause
  is off when unfocused or minimized. A view test builds the window with a
  broken video file and with focus/minimize states without crashing.
- Voice messages: Ogg/Opus output passes `opusinfo` and `ffprobe`; the
  fake-Discord upload test passes (`sends_a_voice_message_upload_and_posts_it`);
  the microphone button is hidden when the plugin is off and when the
  channel lacks attach permission, and shown when both allow it.
- Theme marketplace and online pack UI: exact 404 and offline error notices,
  Retry and Add from URL buttons, SHA-256 refusal, preview, Install/Remove.
- Plugins page controls: see `docs/PLUGINS-AUDIT.md` for every control.
- Reduced motion: Settings > Accessibility switch and desktop sync logic.
- Manual sort is offered in Settings > Folders & DMs, and the core moves
  servers and DMs in the manual order (`organization::tests`). The page's
  drag handle for local folders uses the same reorder widget as a server's
  roles.
- Translator core: `$xx` prefixes, per-channel languages, the channel aware
  translate function and a fake HTTPS provider (request, cache and error
  paths) are tested in `dislarp_core::translator`. The iced test
  `translator_does_not_translate_without_consent` checks that a stale
  Translate action is refused while the plugin is off,
  `translator_plugin_consent_saved_settings_and_visible_errors` checks the
  consent dialog, and
  `automatic_translation_offers_only_new_messages_and_shows_result_or_error_on_the_message`
  checks the timeline Auto trigger and the line under the message.
- Release URL and signing-key audit and 16 px SVG render check: see
  `docs/RELEASE-AUDIT.md`.
- Windows executable build and smoke check (not run on Windows).

## Linux

### Build and start

```bash
cd ~/dislarp
nix develop path:./nix --command bash -c "cd ~/dislarp && cargo build --locked"
target/debug/dislarp
```

Use a real X11 or Wayland desktop session (not a headless shell). Sign in
with your test account if the check needs Discord data.

### 1. Background video: pause, off switch, limits, fallback, CPU

Click path: account card or gear icon -> **Settings** -> **Background** ->
scroll to the background video group.

1. Click **Choose video…**, pick a small MP4 under 64 MiB.
   Expected: the note shows `Using: <path>`, the video plays behind the
   window when **Enable** is on.
2. Click another window (or press Alt+Tab) to lose focus.
   Expected: the video stops changing and holds its first frame.
3. Click **Minimize** on the window, then restore it and focus it.
   Expected: stopped while minimized; resumes when focused again.
4. Click **Enable** off.
   Expected: the video stops and the background image or theme shows
   instead. Click **Enable** on to play it again.
5. Click **Choose video…**, pick a file larger than 64 MiB.
   Expected: a red error says the file is larger than `64 MiB`; the previous
   background stays.
6. Click **Choose video…**, pick a video with a valid MP4 header but damaged
   contents (for example, a real MP4 truncated after its first 24 bytes).
   Expected: no crash; the window falls back to the theme or background
   image.
7. Pick a 4K video and confirm it plays without freezing the window. There
   is no separate pixel-size limit in the code; the decoder draws at the
   window size.
8. CPU use: leave the video playing focused for 30 seconds, then run:

   ```bash
   ps -o pid,pcpu,rss,cmd -p "$(pgrep -n dislarp)"
   ```

   Repeat with another window focused, and with Dislarp minimized. Expected:
   focused playing uses the most CPU; unfocused and minimized are close to
   idle. Write down the three numbers. (CPU use was not measured in the
   headless test environment.)
9. Click **Clear** under the video.
   Expected: the video is removed, and the page says `No background video
   chosen.`
10. Sliders **Opacity** and **Volume**, and switches **Mute** and **Loop**:
    change each and confirm the background changes immediately. With
    **Loop** off the video plays one pass and stops on its last frame; with
    **Mute** off the volume slider controls sound.

### 2. Voice messages: real microphone, upload, limits, gating

Click path: gear icon -> **Settings** -> **Plugins** -> under **Available**,
**Voice Messages** -> consent dialog -> **Enable** (or **Cancel** to keep it
off).

1. Confirm the microphone button (tooltip **Record a voice message**) is in
   the composer in a Discord server channel where your account can attach
   files. Open a channel where you cannot attach files (or remove
   Attach Files from a test channel): the microphone button is hidden.
   Turn **Voice Messages** off in Settings > Plugins: hidden again.
2. With the plugin on, click the microphone button. Speak, watch the timer,
   then click **Send**.
   Expected: a voice message shows as a flat row with a play button, progress
   track and duration in the timeline and plays in Dislarp. Check the same
   message in official Discord: it appears as a voice message and plays there
   too.
3. Record again and click **Cancel**.
   Expected: no message is sent; no recording file is left on disk (check
   the data folder).
4. Click the microphone button and click **Send** after less than 0.1
   seconds. Expected notice: `Record at least 0.1 seconds of audio first.`
5. In Settings > Plugins > **Voice Messages**, change
   **Maximum voice message seconds (5-600)** to `5`, press Enter/leave the
   field, then record for more than 5 seconds.
   Expected: the recording stops at 5 seconds; it can still be sent.
   Enter `1` or `999`: a note explains the 5-600 range and the value is not
   saved. Click **Clear saved voice message settings**: the value returns to
   120.
6. Turn off the microphone device or deny microphone permission, then click
   **Record a voice message**. Expected: a clear failure notice
   (`Dislarp could not record from the microphone.`), no crash.
7. Disconnect the network after recording, then click **Send**. Expected:
   a visible send failure, not a silent loss.
8. Click **Settings** -> **Voice & Video** and check the microphone input
   list; the recorded voice message uses the selected microphone.

### 3. Settings > Plugins controls

Click path: gear icon -> **Settings** -> **Plugins**. Check every control
listed in `docs/PLUGINS-AUDIT.md`:

1. **Online packs**: click **Load online packs**.
   Expected: `Dislarp Theme Pack v1.0.0 · Theme · dislarp-theme-pack` and
   `SHA-256: ab5dd92b6f6eea494c3961b07a1de239df872396310af18240ab135e354c6744`
   appear. Click **Fetch** on it: a Preview card shows Name: Dislarp Theme
   Pack, Version: 1.0.0 and its theme colours. Click **Install**: Settings >
   Themes > **Installed** includes **Deep Purple**. Return to Settings >
   Plugins > **Installed packs** and click **Remove**: the pack disappears
   and the previous theme returns.
2. **Offline**: disconnect the network and click **Load online packs**.
   Expected: red text under the button starts with
   `could not download https://raw.githubusercontent.com/sherlock00717/dislarp/main/plugin-packs/index.json:`
   and continues with `could not reach ...`. No crash; buttons still work.
3. **404**: when the index URL returns 404, the same red line ends with
   `... answered 404 Not Found`. (The automated iced test checks both exact
   strings; you can see this live only while the file is missing from the
   branch the URL names.)
4. **Import a pack**: click **Choose file…** and pick
   `docs/plugin-packs/theme-pack.json`; preview appears; click **Cancel**.
   Paste the JSON into **Paste pack JSON here…**; preview appears; click
   **Install**; then remove it from **Installed packs**. Pick a malformed
   JSON file: red error, nothing installed.
5. **ClearURLs**: toggle on/off; with it on, a message containing a URL with
   `?utm_source=test` shows the cleaned URL; with it off the URL is
   unchanged; keep it inside code spans/blocks to confirm code is not
   touched.
6. **Direct File Download**: toggle on; click an allowed direct image/file
   link in a message and confirm the Save dialog opens and saves the file
   instead of opening the browser; also test a file attachment's **Open
   Link** action. Toggle off and compare (the link opens in the browser).
7. **Embed More Images**: toggle on; check that BMP, ICO, CUR and AVIF
   attachments show as pictures; toggle off and confirm the extra formats do
   not decode.
8. **Better Chat Names**: toggle on; confirm channel names in the sidebar,
   header, search, channel mentions and the window title in a guild show
   capitalized words with spaces instead of dashes/underscores; names sent to
   Discord stay unchanged. Toggle off and compare.
9. **Message Logger**: enable with consent. Send a test message, edit it,
   delete it; change each switch (`Keep deleted messages`, `Keep edit
   history`, `Collapse kept deleted messages`, `Ignore bots`, `Ignore your
   own messages`) and check the effect; enter your test user/channel/server
   IDs in the three ignore fields; click **Clear kept messages** and check
   the note. Nothing leaves the machine.
10. **Translator**: consent comes first. While Translator is off: a
    message's menu has no **Translate** row, searching for `$fr hello`
    searches the typed text without translating it, and the translate box is
    hidden with the note to enable the plugin. Click the **Translator**
    switch: the **Enable Translator?** dialog appears; click **Cancel** and
    confirm the plugin stays off and nothing is sent. Click the switch again,
    read the disclosure and click **Enable**. Enter an HTTPS endpoint, API
    key, source `auto`, target `en`, timeout `10`, max chars `500`. Click
    **Clear translation cache** and see its note. When on, type text in
    **Text to translate** and click **Translate**: a result or a clear error
    appears. Under **Per-channel languages**, enter a channel id, source (or
    leave empty for auto) and target, then click **Add channel languages**;
    **Remove** deletes it. With the plugin on, open a message's menu and
    click **Translate**: a pending line shows under the message, then the
    result or error replaces it. Search for `$fr hello`: the query is
    translated to French first, then searched. For automatic translation,
    add a channel with Auto on, send a new message there (code blocks and
    URLs are skipped): a pending line shows under the message, then the
    result or error; messages already loaded before Auto was on are not
    sent. The consent dialog and Settings description state the caps and that
    the provider may charge. A real provider call is NEEDS-OWNER-TEST.
11. **GIF Provider Switcher**: enable with consent. Click **Use Tenor**, enter
    your Tenor API key and a timeout; open the GIF picker and confirm Tenor
    results load over HTTPS. Repeat for **Use Giphy**; click **Use Discord**
    and confirm Discord GIFs return. Click **Clear saved GIF provider
    settings** and see the note. A real provider call is NEEDS-OWNER-TEST.
12. **Send Stickers As Links**: click the switch; read the risky warning;
    click **Cancel** (stays off), then click again and **Enable anyway**.
    Change each of the four switches and drag the **Sticker Size** slider;
    send stickers in a test channel and check the link and size. Toggle off.
13. **FakeNitro** and **FakeProfileThemes**: click each switch, confirm the
    risky dialog (`Cancel`, `Enable anyway`), and test the override in a
    test guild (Nitro-gated emoji and profile theme). Toggle off after.
14. **Planned**: confirm only `Staff Tag` is listed, with no toggle.
    `Read All Notifications Button` and `Better Animations` are absent, and
    `Embed More Images` and `Better Chat Names` are under Available plugins.
15. **Installed packs**: confirm **Remove** removes a pack and its applied
    theme/keybind overrides, and the removal survives a restart.

### 4. Theme marketplace: online, offline, 404

Click path: gear icon -> **Settings** -> **Themes** -> **Marketplace** tab.

1. With the network on, open the tab.
   Expected: the page loads without an error. `themes/catalog.json` is an
   empty valid catalog today, so no theme cards are expected; if entries are
   later listed, their cards and previews load.
2. Disconnect the network, close and reopen Settings > Themes > Marketplace
   (or click **Try again** after an error).
   Expected: notice `The marketplace can't be shown right now`, error
   `The marketplace couldn't be loaded. GitHub couldn't be reached: ...`,
   and buttons **Try again** and **Add from URL**.
3. Reconnect and click **Try again**. Expected: the notice clears.
4. 404: when the catalog URL returns 404, the error line is
   `The marketplace couldn't be loaded. The theme catalog isn't published
   yet.` with the same notice and buttons. The automated iced test checks
   the exact notice and both error strings.

### 5. Reduced motion and native animation settings (BetterAnimations)

Click path: gear icon -> **Settings** -> **Accessibility**.

1. Under **PLAY GIFS, EMOJI AND STICKERS**, check the choices
   **While Dislarp is focused**, **Always**, **Never**.
2. Turn on **Enable Reduced Motion**. Expected: GIFs, emoji and stickers
   stop; the note `This setting has been automatically disabled because of
   your Reduced Motion setting.` appears; theme animations stay still;
   background videos pause on their first frame.
3. Choose **Always** again. Expected: GIFs/emoji/stickers play again while
   reduced motion remains on; choose **Never** to stop them.
4. Turn on **Sync with computer setting**, then change the desktop setting:
   - Linux GNOME: Settings > Accessibility > Seeing > Reduce Animation;
     KDE: System Settings > Accessibility > Reduce animation.
   - Windows: Settings > Accessibility > Visual effects > Animation effects.
   Expected: Dislarp follows the desktop while synced. Turn **Enable Reduced
   Motion** off/on or unsync and confirm the choice becomes the last desktop
   value as shown in Settings.

### 6. Manual sort and reorder

Click path: gear icon -> **Settings** -> **Folders & DMs**.

1. Under **DM sort** and **Server sort**, **Recent**, **Name**, **Unread**
   and **Manual** appear.
2. Under **Server order**, click the arrows on a server row.
   Expected: the server moves in the list; choose **Manual** server sort and
   check that the server rail follows the new order.
3. Under **Pinned DMs**, click the arrows on a DM row.
   Expected: the DM moves; choose **Manual** DM sort and check that the DM
   list follows the new order.
4. Add two local folders, then drag the **≡** handle left of one folder.
   Expected: the folders swap order; the new order survives a restart.
5. The up/down buttons on a folder still work.

### 7. Linux visual check

Use a real X11/Wayland session and check every screen by eye:

1. Title bar, tray icon and tray menu, About dialog, notification on a test
   mention/DM.
2. Each Settings section: My Account, Voice & Video, Messages,
   Accessibility, Notifications, Discord, Sounds, Advanced, Appearance,
   Themes (all 28 presets), Game Activity, Keybinds, Plugins, Folders & DMs,
   Background, About.
3. Sidebar folders/pins, channel rows, composer, emoji/GIF/sticker pickers,
   message menus, modals, settings dialogs.
4. Expected: readable contrast, no clipped controls, no panic, and no
   missing icons. (Linux visual verification was not possible in the
   headless test environment.)

## Windows

### Start

1. Extract `target/dist/discord/Dislarp-0.5.0-windows-x64.zip` from the
   Windows build (path and checksum are in the final report).
2. Run `Dislarp.exe` from the extracted `Dislarp-0.5.0` folder. Sign in with
   a test account if needed.
3. Check that the window title is `Dislarp`, the tray icon/menu opens, and
   **About** shows version `0.5.0` with no `-dev` suffix.

### 1. Background video (Windows)

Click path: gear icon/account card -> **Settings** -> **Background** ->
background video group.

Run the same steps as Linux section 1:

1. **Choose video…** (a local MP4 under 64 MiB) -> **Enable** on -> video
   plays.
2. Click another window or press Alt+Tab: video holds its first frame.
3. Minimize, then restore and focus: paused, then resumes.
4. Turn **Enable** off: theme/image shows; turn back on.
5. Choose a file over 64 MiB: red error with `MiB`, previous background
   stays.
6. Choose a corrupted video: no crash, theme/image fallback.
7. CPU: open Task Manager (`Ctrl+Shift+Esc`) -> **Details** -> find
   `Dislarp.exe` -> compare CPU while focused playing, unfocused, and
   minimized after 30 seconds each. Record the numbers.
8. Test **Opacity**, **Volume**, **Mute**, **Loop**, **Clear**.

### 2. Voice messages (Windows)

1. Windows Settings > Privacy & security > Microphone: allow desktop apps
   to use the microphone.
2. Dislarp: **Settings** > **Plugins** > **Voice Messages** > **Enable**
   (consent dialog).
3. Open a channel where your test account can attach files; confirm the
   microphone button (**Record a voice message**) shows. Check a channel
   without attach permission: hidden. Turn plugin off: hidden.
4. Click the microphone button, speak, click **Send**.
   Expected: a voice message plays in Dislarp and in official Discord.
5. Record and click **Cancel**: no message, no saved recording.
6. Send after less than 0.1 s: notice `Record at least 0.1 seconds of audio
   first.`
7. Settings > Plugins > **Voice Messages**: set **Maximum voice message
   seconds (5-600)** to 5; record >5 s: stops at 5 s. Enter invalid values
   (1, 999): note shown, not saved. Click **Clear saved voice message
   settings**: returns to 120.
8. Disable the microphone and click record: failure notice, no crash.
9. Disconnect network after recording and click **Send**: visible failure.

### 3. Settings > Plugins (Windows)

Click path: gear icon -> **Settings** -> **Plugins**. Run the same steps as
Linux section 3:

- **Online packs** -> **Load online packs** -> **Fetch** Dislarp Theme Pack
  -> **Install** -> **Remove**.
- Turn Wi-Fi off and click **Load online packs**: red `could not reach ...`
  error. When the URL returns 404: `... answered 404 Not Found`.
- File picker import, paste import, Preview Install/Cancel, malformed JSON
  error.
- Each plugin switch and its sub-controls from `docs/PLUGINS-AUDIT.md`:
  ClearURLs, Direct File Download, Message Logger, Translator, GIF Provider
  Switcher, Voice Messages, Send Stickers As Links, FakeNitro,
  FakeProfileThemes. For Translator, also run the consent checks in Linux
  3.8: no **Translate** row, no translated `$fr` search, and no translate box
  while the plugin is off; **Cancel** on the consent dialog keeps it off.
- Planned list has only `Staff Tag`; no **Read All Notifications Button**,
  no **Better Animations**. **Embed More Images** and **Better Chat Names**
  are under Available plugins with switches; **Direct File Download** saves
  allowed CDN links from messages and from attachment **Open Link**.

### 4. Theme marketplace (Windows)

Click path: gear icon -> **Settings** -> **Themes** -> **Marketplace**.

1. Network on: the page loads without error (empty valid catalog today).
2. Turn Wi-Fi off, click **Try again** or reopen: notice `The marketplace
   can't be shown right now`, error `The marketplace couldn't be loaded.
   GitHub couldn't be reached: ...`, **Try again** and **Add from URL**.
   Turn Wi-Fi on and click **Try again**: clears.
3. 404: error says `The marketplace couldn't be loaded. The theme catalog
   isn't published yet.` with the same buttons.

### 5. Reduced motion (Windows)

Click path: **Settings** -> **Accessibility** -> **Enable Reduced Motion**.
Then Windows Settings -> Accessibility -> Visual effects -> **Animation
effects** off/on with **Sync with computer setting** on. Verify GIFs,
emoji, stickers, theme motion and background video follow; verify the
`automatically disabled` note and `Always`/`Never`/`While Dislarp is
focused` choices.

### 6. Visual and icon checks (Windows)

1. Check each Settings section, theme presets, sidebars, dialogs, pickers
   and notifications for clipping or missing icons.
2. Check the 16 px app icon in Explorer small icons, the taskbar and the
   tray. The 16 px frames now use the simplified cat face (rounded head,
   two pointed ears, two eyes, small nose) for the default, theme, variant
   and ICO icons (`docs/RELEASE-AUDIT.md`).
3. Verify no crash after 10 minutes of normal use with a theme and a
   background video.

## Items that remain unproven until you run this

- Real microphone capture and real Discord voice-message upload.
- Real Translator and GIF provider (Tenor/Giphy) network calls.
- Real network theme catalog and online pack download; 404 and offline
  presentation in a live window.
- Windows runtime behavior, tray, microphone permission and CPU use.
- Linux visual look and tray under a real compositor.
- Background video CPU measurements and damaged-file visual fallback.
- Following the desktop reduced-motion setting on each OS.
- Protection of the new private signing keys and the signed-release update
  flow (see `docs/RELEASE-AUDIT.md`).
