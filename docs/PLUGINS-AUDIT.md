# Settings > Plugins control audit

This audit lists every control on the Settings > Plugins page and what it
does. No control was found that does nothing.

## Online packs

| Control | Action |
| --- | --- |
| `Load online packs` (shows `Loading online packs…` while loading and is not pressable) | Fetches `plugin-packs/index.json` over HTTPS from the Dislarp repository, parses it, and lists its entries. Errors appear in red below the button. |
| Error text below `Load online packs` | Shows the fetch or parse error, for example `… answered 404 Not Found` or `could not reach …`. |
| `Fetch` (one per index entry) | Refuses an entry with no SHA-256 before any request. Otherwise downloads the pack URL over HTTPS, enforces the 1 MiB limit, checks its SHA-256 against the index, and opens the Preview card. Any error appears in red. |

## Import a pack

| Control | Action |
| --- | --- |
| `Choose file…` | Opens the native file dialog for a pack JSON file. Choosing a file fills the File path field and tries to show its preview. |
| `File path` text input | Holds the path used by `Load`. |
| `Load` | Reads the file at the path and parses it into the Preview card or shows an error. |
| `Paste pack JSON here…` text input | Stores pasted JSON and parses it at once into the Preview card or shows an error. |
| `Install` (Preview card) | Registers the pack, applies its theme or keybind overrides, clears the preview, and saves the installed pack. |
| `Cancel` (Preview card) | Closes the preview without installing anything. |

## Available plugins

All switches save their on/off state locally. Risky plugins first open a
dialog with `Cancel` and `Enable anyway`. Privacy plugins first open a dialog
with `Cancel` and `Enable`.

| Control | Action |
| --- | --- |
| `ClearURLs` switch | Enables or disables tracking-parameter stripping and sends the setting to the core (`Action::StripTracking`). |
| `Direct File Download` switch | Enables or disables direct saving of allowed CDN links (`cdn.discordapp.com`, `media.discordapp.net`) instead of opening them in the browser. Applies to bare links in message text and to a file attachment's `Open Link` action; the Save dialog opens and the file goes straight to the chosen path. |
| `Embed More Images` switch | Enables decoding and display of BMP, ICO and CUR pictures that Discord sends; JPEG/JFIF, PNG, GIF, WebP and APNG stay on with the plugin off. AVIF is not supported yet. |
| `Better Chat Names` switch | Enables display-only formatting of channel and room names: words are capitalized and dashes/underscores become spaces in the sidebar, header, search results and popout, mentions, composer placeholder, inbox, unreads, peek, forward and call labels. Names sent to Discord never change. |
| `Message Logger` switch | Enables or disables the privacy plugin after consent. Its sub-controls: `Keep deleted messages`, `Keep edit history`, `Collapse kept deleted messages`, `Ignore bots`, `Ignore your own messages` save their switches; `Ignored people (IDs)`, `Ignored channels (IDs)` and `Ignored servers (IDs)` save the ID lists; `Clear kept messages` clears the in-memory log and shows a note. All of these settings are read by `message_logger`. |
| `Translator` switch | Enables or disables the privacy plugin after consent. `Endpoint URL (https://...)`, `API key (saved on this device)`, `Source language (or auto)`, `Target language`, `Timeout seconds (1-60)` and `Max text characters (1-5000)` save validated settings; invalid values show a note and are not saved. `Clear translation cache` clears the in-memory cache. When the plugin is on: `Text to translate` holds the input, `Translate` sends the explicit text to the endpoint and shows the result or error; a message's menu `Translate` row and a `$xx` search prefix use the same provider; per-channel `Auto: on` sends new messages in that channel automatically (off by default; code blocks and URLs are skipped; at most 10 messages and 5000 characters per minute), and each message shows its pending, result or error line. The consent text says that the provider may charge. When off, a note says to enable the plugin. |
| `GIF Provider Switcher` switch | Enables or disables the privacy plugin after consent. `Use Discord`, `Use Tenor` and `Use Giphy` choose the provider; `GIF provider API key (saved on this device)` and `GIF provider timeout seconds (1-60)` save the key and validated timeout; `Clear saved GIF provider settings` resets them and shows a note. The GIF picker reads these settings. |
| `Voice Messages` switch | Enables or disables the privacy plugin after consent. `Maximum voice message seconds (5-600)` saves a validated maximum and refuses invalid values with a note; `Clear saved voice message settings` resets it and shows a note. The composer shows the microphone button only when this plugin is on and the conversation allows attachments. |
| `Send Stickers As Links` switch | Enables or disables the risky plugin after `Enable anyway`. `Send links directly`, `Ignore embed permissions`, `Send animated stickers as links`, `Highlight animated stickers` save their switches; the `Sticker Size` slider saves the size used when rendering sticker links. |
| `FakeNitro` switch | Enables or disables the risky plugin after `Enable anyway`; it turns on the fake-Nitro override used by the client. |
| `FakeProfileThemes` switch | Enables or disables the risky plugin after `Enable anyway`; it turns on profile theme override handling. |
| `Remove` (one per installed pack) | Unregisters the pack, removes any theme or keybind overrides it applied, and updates the saved pack list. |

## Planned

This name is shown with no controls: `Staff Tag`. `Read All Notifications
Button` and `Better Animations` were removed from this list: the first
duplicates existing Mark All as Read and Mark read/unread commands, and the
second is covered by the native Settings > Accessibility reduced-motion and
animation settings. `Embed More Images` and `Better Chat Names` now have
switches and are listed under Available plugins.
