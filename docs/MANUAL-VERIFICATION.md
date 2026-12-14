# Manual verification procedure

This is the exact procedure for the checks that need a human or a display and
are not covered by the automated tests. Run it on a machine with X11/Wayland
available.

## 0. Build

```bash
cd ~/dislarp
nix develop path:./nix --command bash -c "cd ~/dislarp && cargo build --locked"
```

The binary is `target/debug/dislarp`. The automated smoke check is
`target/debug/dislarp --smoke-test` (part of `scripts/check`).

## 1. Startup

1. Run `target/debug/dislarp` with `DISPLAY` or `WAYLAND_DISPLAY` set.
2. Expected: the window opens; logs show `starting the iced window`; no panic.
3. Expected: without a Discord login the login screen appears (Discord
   login must be done by hand; no credentials are touched).

## 2. Main window and navigation

1. Click each navigation item (Chat, Calls, ...).
2. Expected: the main view switches; no crash.

## 3. Themes

1. Settings > Appearance > Themes.
2. Click each of the 28 built-in presets, then Apply/switch.
3. Expected: the UI restyles immediately and the choice persists after a
   restart.

## 4. Background settings

1. Settings > Background.
2. Pick an image file, then an invalid path, then clear.
3. Expected: the image loads and becomes the background; an invalid path
   shows an error and keeps the previous background; clear restores the
   default (no background).

## 5. Folders, pins and sorting

1. In the sidebar, right-click a server row: the place menu appears with its
   actions.
2. Create a folder, rename it, move a server into it, delete it.
3. Pin a DM channel; unpin it.
4. Drag a channel to reorder it among other channels (drag from the row's
   top or foot).
5. Expected: folder create/rename/delete/move works; pinned DMs stay
   pinned; dragging reorders channels; restarting keeps folders, pins,
   ordering and sort mode.

## 6. Sorting and context menus

1. Right-click a channel, category or DM row.
2. Use the menu actions (mute, notifications, pin, ...) and try an invalid
   action (e.g. a move into a deleted folder).
3. Expected: the menu opens with the place's choices; invalid actions are
   refused or reported.

## 7. Plugin page

1. Settings > Plugins.
2. Toggle ClearURLs on and off.
3. Import a pack from a file: the preview appears, then an explicit
   confirmation; apply it.
4. Import a malformed pack: an error is shown; nothing is installed.
5. Expected: every plugin either works or is shown as not implemented.

## 8. ClearURLs controls

1. In a message with a tracking URL, with ClearURLs on, the URL's
   tracking parameters are removed.
2. With ClearURLs off, the URL is untouched.
3. URLs inside code spans and code blocks are untouched.
4. Expected: only URLs outside code are cleaned; text without URLs,
   malformed URLs and code content are unchanged.

## 9. Keybinds

1. Settings > Keybinds: rebind a key, detect a conflict, reset to default.
2. Expected: rebinding works, a conflict with an existing binding is
   reported, reset restores defaults, and the choice persists.

## 10. Settings persistence

1. Change theme, folders, pins, plugins and keybinds.
2. Restart the app.
3. Expected: all changes survive.

## 11. Error and empty states

1. With no servers, folders or channels: the sidebar shows the empty
   state.
2. Try an invalid background path, a missing image file, a malformed
   plugin pack and an unreachable theme marketplace URL.
3. Expected: each shows a clear error or fallback, and no crash.
