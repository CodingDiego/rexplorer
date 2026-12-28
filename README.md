# rexplorer

A Windows file manager in Rust that hosts the Windows shell namespace and renders it with plain Win32
controls. Fast on the common path, delegates everything else to the shell, and falls back to Windows
Explorer (embedded in the window) for folders it cannot list.

rexplorer is not affiliated with or endorsed by Microsoft. Windows and File Explorer are trademarks of Microsoft
Corporation; they are named here only to say what rexplorer replaces.

Supported Windows: Windows 10 22H2 and Windows 11. Older versions are not supported. The release job smoke-tests
every release on GitHub's hosted images before it publishes: Windows Server 2025 (x64, build 26100), Windows Server
2022 (x64, build 20348, which has the Windows 10 generation of the shell) and Windows 11 on arm64 (build 26200).
Windows 10 22H2 itself is not among the hosted images and has not been run. The numbers below come from Windows 11
only.

Every release is listed in [CHANGELOG.md](CHANGELOG.md). The newest is 1.6.0 (2026-12-28); 1.0.0
(2026-11-14) was the first stable release of the 1.x line. If you still use 0.2.0, update: it can rename the wrong file (fixed since
1.0.0-rc.1, see the changelog). Dependency upkeep and translations are described in
[CONTRIBUTING.md](CONTRIBUTING.md).

Using rexplorer day to day (install, revert, keys, settings, troubleshooting): [docs/USER-GUIDE.md](docs/USER-GUIDE.md).
How it is built (crates, threads, messages, timers): [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Building needs
Rust 1.88 or newer (`rust-version` in `Cargo.toml`).

Layout:

- `crates/core`: headless shell layer (folders, items, menus, notifications). Tested against the real shell.
- `crates/app`: the Win32 window. No logic beyond plumbing.

```
cargo test -p rexplorer-core
cargo run --release
cargo run --release -p rexplorer-core --example bench -- <folder>
```

## Phase 0 result: enumeration through the shell is fast enough

Folder of 100,000 files in `%TEMP%\rexplorer-bench`, release build, warm cache, 2026-10-09:

| Step | Time |
|---|---|
| `IShellFolder::EnumObjects`, all 100k PIDLs | 130–150 ms |
| Display names for all 100k (the list only needs visible rows) | 46 ms |
| Attributes (folder flag) for all 100k | 31 ms |
| Sort with `CompareIDs` | 66–69 ms |
| Floor: .NET `Directory.GetFileSystemEntries` | 93 ms |
| PowerShell `Get-ChildItem` for scale | 2052 ms |

Decision: keep pure shell enumeration for every folder type. No filesystem fast path.

## Features (Phase 1 and Phase 2 through step 8)

Everything shown is a shell item: names, columns, icons, sorting, context menus, file operations, rename, live
updates and drag and drop all come from the shell. rexplorer draws; the shell does the work.

### Look

![Light theme](docs/screenshots/light.png)
![Dark theme](docs/screenshots/dark.png)
![Home](docs/screenshots/home.png)

In the spirit of GNOME Files and the macOS Finder: one flat header bar, a sidebar of places, pill-shaped path and
controls, the list and the preview in rounded cards, no 1 px borders except a thin outline on the fields and buttons
you type in or press, and a two-pixel ring for keyboard focus. The frame, tab strip, header, sidebar and
status bar share the theme's `background`; cards and fields use its `surface`; selections are `selection` pills.
The system title bar takes the `background` color, so it reads as part of the header.
The cards' corners (the list, the Home page, the preview) are painted antialiased in the frame color, with 4x4
samples per pixel, at 10 px scaled to the DPI; the scroll bars' corners too. The embedded Explorer view and the
command palette keep a plain GDI window region.

### Window

Top to bottom: a tab strip of pill-shaped tabs (an All tabs button lists those that do not fit); a 44 px header bar (a Back / Forward segment, Up, Refresh, the
path bar, a 220 px search field, Terminal, Connect, Settings); a 44 px command bar (below); the places sidebar beside the
list card (or the Home page) and the preview card; a status bar (centered item and selection counts, search progress; the profile on the
right). The 8 px gaps between the left pane and the cards are splitters (drag to resize, 120 to 600 px). The window
follows the theme (title bar color, Mica when the theme asks for it, themed list, header, Edits and fonts that follow
the monitor DPI). Minimum size 640x400. Windows' Text size (Settings > Accessibility > Text size, 100-225%) grows
the fonts, live, and every bar, row and heading is one measured line of its text plus its padding
(a very short window trims the padding first); file icons follow the display scale only, command glyphs grow from 16 to 20 px. The
sidebar and side panes grow at most a quarter and give way before the file list, which keeps room for its names;
user-set widths and the search field do not grow, so long text gets an ellipsis. Folder options and Connect pick up a Text size change when reopened, and rebuild their fonts when
dragged to a monitor with another scale. They never leave the screen's work area: where their content is larger
than it (a large text size on a small screen) they scroll, and the palette shows the results there is room for.

Sidebar, every row read from the shell with its localized name and icon:

- **Home** ("Inicio" on a Spanish Windows) on top, without a section title.
- **Favorites**: the profile's bookmarks, then the folders of Quick Access: first the pins (the known folders, the
  Recycle Bin, your own), each marked with a pin, then the frequent folders, both in the shell's order. A place is
  listed once. Quick Access's recent files are not listed, a `.zip` among them (a folder to the shell).
- **This PC**: a row for This PC itself, then the drives, connected MTP phones and other devices This PC shows (not the user folders it also
  lists).
- **Devices**: what the desktop root adds that is neither a file on the desktop nor a place shown elsewhere: Phone
  Link phones (`%USERPROFILE%\CrossDevice\...`) and Linux (WSL). Left out when empty.
- **Cloud**: the cloud-sync roots found on this machine (OneDrive, Google Drive, Dropbox, iCloud Drive); left out
  when there are none.
- **Network**.

Click a row to go there; the row of the current folder, or of its nearest ancestor, is highlighted. Right-click a
pinned Quick Access folder for **Unpin from Home**, a frequent (not pinned) one for **Pin to Home** or **Remove
from Home**, a bookmark for
**Remove bookmark** (its `bookmark.<label>` line leaves settings.ini). Pinned and frequent are told apart by the
shell's `System.Home.IsPinned` property. The rows are built on a worker thread, rebuilt when the window is activated, every 30 s while the sidebar shows, when a drive comes or goes, and right after
a pin or unpin from rexplorer, so the sidebar fills in after the first listing. More > **Folder tree** (a check
item) shows the shell's folder tree right of the sidebar, or at the left edge when the sidebar is off; it follows
the current folder, and opens the way to it only with Explorer's "Expand to open folder" option on (it follows Explorer's setting; the profile key `expand_to_folder` overrides it) and only on local disks and the quick roots (desktop, This PC, Home, Quick access). The two panes share one width, set by the splitter after the last one. Ctrl+B shows or hides
only the sidebar.

The folder background's right-click menu opens as Explorer's does: **View** and **Sort by** submenus, **Refresh**,
**Paste** (enabled with files on the clipboard) and **Pin to Home**, each with its command-bar glyph, then the
shell's own entries (Open in Terminal, the editors' "Open with", Give access to, New, Properties).

Pins: **Ctrl+D**, **Pin to Home** at the top of the list's context menu, or More > **Pin to Home** run the shell's
own "pin to Home" verb on the selected folders, or on the current folder when nothing is selected. The pin lands
in Explorer's Quick Access too, and unpinning from either side shows in both.

Loading: a navigation shows where it goes at once. The title, tab, path bar and sidebar take the destination's
name, the status bar reads "Loading…", and when the folder takes longer than 120 ms the list shows eight pulsing
placeholder rows until it arrives (a slow Network folder, a sleeping drive). Fast folders never flash. A refresh
keeps the current items on screen. If the place cannot be opened, the previous one comes back with the error. A
search shows the same placeholders, with "Searching…", until its first result.

Path bar: click a crumb to go there (the current folder, the last crumb, refreshes), its chevron lists the
subfolders of any shell folder (drives, shares, This PC, Network, Control Panel; listed in the background, so a slow
share does not hold the window), the folder icon on the left lists the desktop's places (Home, This PC, Libraries,
Network, Control Panel, Recycle Bin and the desktop's folders, as Explorer's leftmost chevron), and a click on the
empty area turns it into an address Edit (a path, a `shell:` name, a `::{CLSID}` or a path inside a .rar). A long
parent folder name is cut at about 160 px (scaled with the display and text size) with "...", the current folder
gets the rest of the space, and a cut crumb shows its full name in a tooltip.

Taskbar: every window, and the Start menu shortcut an install makes, carry the AppUserModelID
`CodingDiego.rexplorer`, so they group on one button whose jump list has Frequent (Quick Access's frequent folders),
Recent (rexplorer's recent folders) and a New window task. A copy that was never installed gets the same list.

Command bar, as in Windows 11 Explorer: **New** v (Folder, which is created and then renamed in place, then the
shell's own New submenu: shortcut, text document and so on) | **Cut**, **Copy**, **Paste**, **Rename**, **Share**, **Delete**
| **Sort** v (the listing's columns, the active one checked, then Ascending / Descending), **View** v (Details,
Icons, Thumbnails, then Sidebar, Folder tree and Preview pane, all with checks) | **More** (...), and on the right
a **Preview** toggle. The buttons are enabled from the current state and update on a selection change, a tab
switch, the end of a load and a clipboard change: Cut and Rename need a shell folder (Rename exactly one item),
Copy and Delete also work on search results (on Home, Delete takes a cloud file the shell cannot delete, such as one
shared with you, off the page: Ctrl+Z brings it back), Paste needs files on the clipboard, New is off on Home,
Share needs a selection in a shell folder or on Home. Share opens the Windows share sheet over the window for the
selected files (through `IDataTransferManagerInterop`; the shell's own "Windows.ModernShare" verb refuses a
desktop window); folders cannot be shared, as in Explorer, and a selection without files beeps.
Delete with Shift deletes permanently, as in the list. Cut, Copy, Paste, Rename and Delete run the shell's own
verbs. The old list / grid view segment is gone: the views are in View v and on Ctrl+Shift+1/2/3.

Home page: Home and Quick Access open a page of their own in the list's place, drawn like Explorer's: a "Quick
access" title, a responsive grid of 280x72 folder tiles (as many columns as fit, re-flowed on resize and DPI change) (40 px icon, name, the parent folder relative to the
profile, a pin glyph on pinned folders only), three pills and a table of files (icon, name with its folder
below, Date modified, Type, Size, Status (the cloud state from `System.StorageProviderUIStatus`, empty for local
files), and Activity when the shell has any, e.g. "X edited this" on cloud files; column titles from the shell, so
localized), newest access first. A click on a column title sorts by it (again: the other way), as does the Sort
menu (a column, then Ascending / Descending); the sort lasts for the session and keeps the selection. The pills filter the table: **Recent** (the recent
files), **Favorites** (files added to Favorites) and **Shared** (files shared with you, the shell's "shared"
group); each tab keeps its own pill (not saved). Empty tables read "No recent files", "No favorites yet" or
"Nothing shared with you". A file the shell lists in two groups (recent and a favorite) is one row with both. It scrolls (wheel and
scroll bar) and follows the theme and the DPI. Hover, click (Ctrl+click toggles), double-click or Enter opens;
right-click shows the shell's context menu, with **Unpin from Home** on pinned tiles and **Pin to Home** on
frequent ones (the shell's own entries, such as add to or remove from Favorites, refresh the page); right-click on empty
space (or Shift+F10 / the Menu key with nothing selected) shows Home's own menu: Refresh, **Show recently used files** and
**Show frequently used folders** (ticked toggles; they flip the Folder options keys live and in settings.ini) and
**Folder options...**; Left / Right step one entry, Up / Down move a whole row of tiles, PageUp / PageDown a page, Home / End,
Ctrl+A selects the rows, Delete deletes, F5 refreshes, F2 renames in place. The status bar, the preview pane and
the command bar follow its selection. While Home loads,
the list's placeholder rows show as for any folder.

More menu: the commands for files, folders and the view (Undo, the selection, Folder tree, Pin to Home, Open in
Explorer and so on), and **Quick access**: the profile's bookmarks and the cloud-sync roots.

Settings button (the gear at the right end of the header bar, Alt+S): its menu holds what is about rexplorer itself.
**Check for updates...** and **Check for updates automatically** (see "Update check" below), **Folder options...**, the
settings folder, **Make rexplorer the default file manager...** (or, once it is, **Give folders back to Windows
Explorer...**), **Install rexplorer...** (in the installed copy, **Uninstall rexplorer...**; each asks first, listing what
changes; see below) and About.

**Folder options...** (Settings button) is a themed tabbed dialog with OK, Cancel and Apply. General: the start folder (Home,
This PC or the profile's own), single or double click to open with the underline choice (`underline_titles`), Home's
Privacy switches (`show_recent`, `show_frequent`, `show_cloud_files`: "Show files from Office.com", the cloud files of
the Microsoft account) and a Clear button for the Ctrl+P recent folders list (rexplorer's own `recent.txt`; Windows'
Recent folder is never touched) that also brings back the Home rows Delete hid, and **Check GitHub daily for a new version**
(`check_updates`, off by default, also asked by `--install`; see "Update check" below). View: hidden files, hide extensions (folder lists and search results alike; ZIP and CAB files count as files, and a
rename keeps the hidden extension), status bar
(`show_status`), shell preview handlers in the preview pane (`preview_handlers`), check boxes to select items
(`item_checkboxes`), hiding protected operating system files (`show_protected`), icons instead of thumbnails
(`never_thumbnails`), compact view (`compact_view`), the full path in the title bar (`full_path_title`), pop-up
descriptions (`item_tips`), Apply to Folders and Reset Folders, and the search and hover-preview delays (clamped to 50..5000 and 200..10000 ms). Search: whether a
walk of a non-indexed place enters system folders (`search_system`) and archives such as ZIP and CAB (`search_archives`).
Every change is written to the active profile in settings.ini and applies at once; Restore defaults resets one tab.

### What a tab can show

- **A shell folder**: filesystem, virtual (This PC, Recycle Bin, Control Panel...), zip files (the shell browses
  them as folders), network shares, `ftp://` URLs where the shell supports them. `sftp://` addresses are listed by
  rexplorer itself over Windows' own ssh.exe (OpenSSH Client). A filesystem folder the shell
  lists as empty but Windows refuses to read (`C:\System Volume Information`) says so in the status bar: "Access
  denied: <the error> (Ctrl+Shift+E opens it in Explorer)".
- **Home**, where a first run starts: the shell's own Home folder, so the pinned folders (above, as folders sort
  first) and the recent files, with the shell's columns. Enter on a recent file opens it with its default verb; Up
  goes to This PC.
- **A .rar archive**: Enter on a .rar file, or type a path to it or inside it (`C:\x\a.rar\docs`). Columns
  Name, Date modified, Type, Size; directories first. Enter on a directory enters it, Alt+Up goes up
  (at the archive's root: back to its folder), Backspace goes Back, Enter on a file extracts it to
  `%TEMP%\rexplorer-archive\<hash>\` (cached per archive and modification time) and opens it with its default
  app. Right-click: **Extract all to...** (folder picker) or **Extract here** (the archive's folder). Extraction
  never replaces a file already in the target, and never writes a member whose name would land outside it (a `..`
  step, a drive letter, or a `:` that would make a hidden stream); both kinds are skipped and counted in one
  message. Members with a `:` in their name (made on Linux or macOS) are not listed. Members show their type's
  icon in every view; pictures get thumbnails (up to 256 MB of extracted pictures per folder view, none in a solid
  archive), and pictures and text up to 32 MB a preview. To show them, members
  are extracted to `%TEMP%\rexplorer-show-<pid>`, removed when the tab closes and when rexplorer exits. Archives
  are read-only: no rename, delete or drop. The archive is listed on a worker thread.
- **Search results**: type in the search box and press Enter (Ctrl+F focuses it). The search walks the current
  folder and every subfolder on a worker thread (archives, links and hidden `C:\$...` folders are skipped);
  results stream into the list as each folder finishes, with columns Name, Folder, Type, Size. The tab and
  window title read `Search: <text>`. Escape stops the search and keeps what it found; F5 runs it again;
  navigating anywhere stops it. When rexplorer runs elevated (`rexplorer --elevated` from an admin console; an
  elevated start without the flag restarts itself unelevated, as Explorer never shows an elevated folder window)
  and the folder is a drive root, the drive's NTFS index (read once per drive from the MFT, then kept for the
  session) answers instead, up to 5000 results. Unelevated, a folder the Windows Search index covers is searched
  through the index, and the folders its rules leave out below it (AppData in a profile) are walked; a folder the
  index does not cover, a stopped Windows Search service, or Search inside archives uses the walk alone. Index
  results match the real file name (extension included) and are as current as the index.
  Enter on a result opens it (folders and .rar files in place); the context menu, Delete and Ctrl+C / Ctrl+X work
  on results from any number of folders. Back from a folder opened out of the results returns to them with their
  selection, scroll and sort; a tab keeps its last 4 result lists, and Back to an older one opens its folder.
- **The embedded Explorer view**: a folder that exists but cannot be listed (a phone, an odd namespace
  extension) opens in an Explorer view hosted in place of the list. The breadcrumb, title and address follow
  it; navigating inside it to a folder the list can show brings the list back, as does going anywhere else.
  Ctrl+Shift+E still opens real Explorer. A name that does not resolve shows an error.

### Keys

| Keys | Action |
|---|---|
| Enter, double-click | Open folder, archive or archive directory in place; open a file with its default verb |
| Alt+Up | Up (folder, archive directory, archive's folder, or the searched folder) |
| Alt+Left or Backspace / Alt+Right, mouse back / forward buttons | Back, forward (Backspace goes Back, as in Windows 11 Explorer; before 1.0.0-rc.1 it went up) |
| F5, Ctrl+R | Refresh (a search runs again) |
| Ctrl+L, Alt+D | Edit the address over the breadcrumb |
| F4 | Edit the address, with up to 16 recent places listed under it, newest first (rexplorer's own recent places, not Explorer's typed paths); pick one to go there |
| Escape (address) | Closes the suggestion list first; a second Escape leaves the address |
| Ctrl+F | Search box (Enter searches, Escape stops and returns to the list) |
| Escape (list) | Stop a running search |
| F2, Delete, Shift+Delete, Ctrl+C/X/V, Ctrl+A, Alt+Enter | Shell verbs on the selection (F2 on shell items only). In 0.2.0, typing in a rename box opened from a window with Back history went Back and Enter could rename the wrong file; fixed in 1.0.0-rc.1, see [the parity checklist](docs/EXPLORER-PARITY.md) |
| Right-click | Full shell context menu (Shift adds the extended verbs); the background adds View, Sort by, Refresh, Paste, Paste shortcut, Pin on top; a program (.exe, .bat, .cmd, .com, .msi, .msc) gets Run as administrator first; archives get the extract menu |
| Ctrl+Shift+Enter | Run the selected program as administrator (the shell's runas verb; Windows asks for consent) |
| Ctrl+Shift+E | Open the current folder in Windows Explorer (an archive: its folder) |
| Ctrl+T, Ctrl+W | New tab at the start place, close tab (closing the last tab closes the window) |
| Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+1..8, Ctrl+9 | Next, previous, nth, last tab |
| Middle-click a folder | Open it in a background tab (middle-click a tab closes it) |
| Ctrl+P | Palette: recent places, bookmarks, cloud roots and the current subfolders, fuzzy matched |
| Ctrl+D | Pin the selected folders (or the current folder) to Home |
| Right-click a sidebar row | Unpin from Home (pinned folders), Pin to Home or Remove from Home (frequent folders), Remove bookmark (bookmarks) |
| Ctrl+` | Terminal (Windows Terminal, else cmd) in the current filesystem folder |
| Ctrl+B | Show / hide the sidebar (the folder tree stays as it is; More > Folder tree toggles it) |
| Alt or F10 alone | Focus the command bar (Windows 11 Explorer has no menu bar either); again returns to the view |
| Alt+S | Settings button: opens its menu (updates, Folder options, install, About); Esc closes it |
| Alt+P | Show / hide the preview pane (text in a monospace Edit, preview handlers in place, else a thumbnail) |
| Ctrl+Shift+1 to 8, View menu | As in Explorer: extra large, large, medium and small icons, list, details, tiles, content. Thumbnails is in the View menu (`cmd.view_thumbnails` has no default key) |
| Ctrl+wheel | Step through the nine views, one per notch |
| Alt+Shift+P | Details pane (shares its place with the preview pane) |
| Details pane focused | Up, Down, Home, End move between the values kept in the file; Enter or F2 edits one (Enter writes it, Esc or leaving drops it), 0 to 5 rates; Esc returns to the view |
| Ctrl+Shift+C | Copy the selected paths as text (the folder's path when nothing is selected) |
| Ctrl+numpad Plus | Size every column to fit |
| Tab, Shift+Tab | Next, previous pane, like F6 (in a rename box Tab still renames the next item) |
| Escape after Ctrl+X | Cancel the cut |
| Sidebar focused | Arrows, Home, End, PgUp, PgDn, Enter, Esc, type a letter, Shift+F10 |
| Tab strip focused | Left, Right, Home, End, Enter, Esc, Shift+F10 |
| Home page | Shift and Ctrl with arrows, Space, Ctrl+Space, type a letter. Down past the last row of tiles (or Up from the first table row) reaches the Recent / Favorites / Shared pills: Left and Right move, Space or Enter picks one, Delete and F2 do nothing there |
| Ctrl+Shift+N | New folder, then rename it |
| Ctrl+N | New window on the current folder (it saves no tabs, placement or recents) |
| Ctrl+Enter, Ctrl+double-click | Open the folder in a background tab |
| Ctrl+Z, Ctrl+Y | Undo, redo: rename, new items (the toolbar's New and the context menu's New submenu), delete to the Recycle Bin, paste (Keep-both copies included; a Skip leaves nothing to undo), drops on the list, the sidebar, crumbs, tabs and Home. `--desktop-icons` has its own for its Delete, rename, paste and drops. Undo touches only an item it can prove it made or moved: the file id it recorded, or for a paste or drop a name that was free before, of the shell's form (`x`, `x (2)`, `x - Copy`), holding the source's size and time (folders: the name only) |
| Ctrl+I | Invert the selection |
| F3 / Ctrl+E | Search box |
| F6, Shift+F6 | Next, previous pane (view, breadcrumb, address, search, sidebar, tree, tab strip, navigation toolbar, tools bar, command bar). The details pane is the last stop while it shows a value that can be edited; the preview pane is not one: it holds nothing to operate. From inside a text preview or a preview handler, Tab and F6 move on and every other key stays in the preview |
| Breadcrumb focused | Left, Right, Home, End move along the path; Enter goes there; Down, Alt+Down or Space opens that folder's list; Left on the first shown crumb, when some are hidden behind "...", opens the same menu a click on "..." does; Esc returns to the view |
| A toolbar focused | Left, Right, Home, End move between buttons (no wrap; disabled buttons are skipped); Enter or Space presses; Down or Alt+Down opens the menu of New, Sort, View, More or Settings; Esc returns to the view |
| F11 | Full screen |
| Right-click a column header | Choose columns |
| Right-click Back / Forward, hold it about 0.5 s, or Down on a focused one | History menu |
| Drag a tab, right-click a tab | Reorder; drop it on another rexplorer window to move it there, anywhere else to open it in a new window (the last tab stays); Duplicate, Close others, Close to the right |
| Connect button | FTP dialog (host, port, user, password, path); the `ftp://` URL opens in a new tab |
| Folder tree focused | The shell's own tree with its own keys: Up, Down, Left (collapse), Right (expand), Home, End, type a letter; the folder the selection lands on opens |
| Palette open | Type to filter; Up and Down move; Enter goes there; Esc closes |
| Folder options, Connect | Tab and Shift+Tab move between controls and scroll the one they land on into view; Space toggles a check box; arrows move inside a radio group and inside the Advanced list (Home and End too); Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+PageDown and Ctrl+PageUp switch tabs; Enter presses the focused button, anywhere else OK; Esc cancels |

Shortcuts work while the tree, the search box or the embedded Explorer view has the focus, except Enter and
Escape, which those keep.

They can be rebound in a `[keys]` section of `settings.ini`: one line per command, `cmd.new_tab=Ctrl+Y` or
several chords ``cmd.terminal=Ctrl+Alt+T, Ctrl+` ``. A key that types or edits text (Space, Backspace) without Ctrl
or Alt would also fire while you type in the address bar. Commands: `cmd.back`, `cmd.forward`, `cmd.up`, `cmd.refresh`,
`cmd.address`, `cmd.address_history`, `cmd.explorer`, `cmd.enter`, `cmd.escape`, `cmd.properties`, `cmd.new_tab`, `cmd.close_tab`,
`cmd.next_tab`, `cmd.prev_tab`, `cmd.palette`, `cmd.terminal`, `cmd.toggle_sidebar`, `cmd.toggle_preview`,
`cmd.search`, `cmd.pin`, `cmd.view_details`, `cmd.view_icons`, `cmd.view_thumbnails`, `cmd.view_extra_large`,
`cmd.view_medium`, `cmd.view_small`, `cmd.new_folder`, `cmd.open_tab`, `cmd.fullscreen`, `cmd.invert_selection`,
`cmd.next_pane`, `cmd.prev_pane`, `cmd.new_window`, `cmd.undo`, `cmd.redo`, `cmd.view_list`, `cmd.view_tiles`,
`cmd.view_content`, `cmd.toggle_details`, `cmd.copy_path`, `cmd.fit_columns`, `cmd.paste_shortcut`,
`cmd.run_as_admin`, `cmd.settings`. A line for `cmd.next_pane` or
`cmd.prev_pane` also replaces Tab. A chord is `Ctrl`, `Alt`,
`Shift` in any combination plus a key: a letter, digit or backquote (these need Ctrl or Alt, so typing keeps
working), `F1`..`F24`, `Left`, `Right`, `Up`, `Down`, `Enter`, `Esc`, `Tab`, `Space`, `Backspace`, `Delete`,
`Insert`, `Home`, `End`, `PageUp`, `PageDown`. A command whose line has no valid chord keeps its defaults.

Icon and thumbnail images render on a worker thread and land as they finish; the last 512 are cached. In both
icon views and in the preview pane a folder shows the shell's composed thumbnail, as Explorer's: the folder with a
peek at a file inside (a picture strip, a document sheet; the shell picks the file). Drag items
out of the list to anywhere that accepts files (**currently unreliable**: other programs often never see the
drag, [#75](https://github.com/CodingDiego/rexplorer/issues/75)), or drop files onto a folder item or the list
background. A drag the target refused or you cancelled shows no message, as in Explorer; only a failure of the drag
itself does. Each drag that applied nothing adds one line to `rexplorer.log` (see the files below) with its outcome,
the error code, whether a mouse button was down and how long it lasted, without file names.

### Command line

```
rexplorer [options] [folder...]
  --select <path>     open the parent folder with <path> selected (also /select,<path>)
  --profile <name>    use the named settings profile
  --new-tab, -t       open in a new tab of the running window
  --search <text>     start with a search for <text>
  --register          make rexplorer the default file manager (folders, drives, Win+E), recorded so it can be undone
  --unregister        give folders back to Windows Explorer (undo --register)
  --setup             open the setup window: install, update or change the install options
  --install           copy rexplorer to %LOCALAPPDATA%\Programs as a normal program (Start menu, Settings > Apps); Explorer still opens folders
  --uninstall         give folders back to Explorer, then undo --install
  --quiet             with --install, --uninstall, --register, --unregister or --import-explorer: no dialogs, a failure rolls back; the exit code is the result (0 done, 1 failed)
  --check-updates     with --install: look for new versions once a day (answers its question with yes)
  --no-check-updates  with --install: do not look for new versions (answers its question with no)
  --import-explorer   copy Windows Explorer's settings into the active profile (backs up settings.ini)
  --overwrite         with --import-explorer: also replace values you changed in rexplorer
  --recover           restore the previous session after a crash
  --desktop           run the helper that shows rexplorer's context menu on the desktop
  --desktop-icons     show the desktop's icons in a rexplorer window (opt-in, primary monitor)
  --new-window        open a separate window (does not hand off; saves no session)
  --elevated          when started elevated, stay so (drive-wide indexed search) instead of restarting unelevated
  -h, --help          show this help
```

Folders may be paths, `shell:` names, `::{CLSID}` strings, UNC paths or .rar paths. Explorer's own arguments
work too, for a program you point at rexplorer instead of `explorer.exe`: `/select,<path>` (also `/select,` followed by
the path as the next argument), `/e,<path>`, `/root,<path>`, `/n`, `/separate`, chained with commas
(`/n,/e,/select,C:\x`); a file path opens its folder with the file selected (.zip and .rar files open as folders); a
trailing backslash, or the trailing quote some callers leave (`"C:\"` arrives as `C:"`), is dropped; an unknown `/`
switch is skipped, as Explorer does. An `http:`, `https:`, `mailto:` or `ms-settings:` link or `shell:AppsFolder\<app>`
that is the only argument is opened by itself, and an `/idlist,...` without a path goes to `C:\Windows\explorer.exe`
(with CreateProcess), rebuilt from its switches and handle; the process then exits. A link
beside anything else, or any other `scheme:` text, is refused ("Cannot open"). A second launch hands its folders (and `--search`) to the running window and
exits (36-78 ms measured from process creation to the new tab's title); a second launch without folders (Win+E once
it is the default) opens a tab at the profile's start place. One instance runs per settings folder, so a launch with
another `%APPDATA%` (the smoke test) runs on its own. A plain first launch opens a tab at the start place, as
Explorer does (view and panes still come from the session); a launch with folders opens just those. After a crash
the process relaunches itself with `--recover`; each `--recover` start
counts itself in `%APPDATA%\rexplorer\crash-count.txt`, and the second within 60 s opens the folder in Windows
Explorer instead of running (so a crash loop stops at Explorer). A start without `--recover` resets the count.
Ctrl+Shift+E and the fallbacks start `%SystemRoot%\explorer.exe` by full path, so they always reach Explorer.

From 1.0 these options keep their meaning until 2.0: `--select` and `/select,`, `--profile`, `--new-tab` and `-t`,
`--search`, `--register`, `--unregister`, `--install`, `--uninstall`, `--import-explorer`, `--overwrite`,
`--recover`, `--elevated`, `-h` and `--help`, and the Explorer argument forms above. `--new-window`,
`--desktop-icons`, `--desktop`, `--quiet`, `--check-updates` and `--no-check-updates` are not frozen: they may change
in any release.

`--quiet` is for scripted installs (the winget package and the scripts below): with `--install` or `--register` it
skips the question, rolls back a failure without asking and shows no summary; with `--uninstall` or `--unregister`
it skips the question and shows no summary. Exit codes: 0 done, 1 failed, and 2 when you answer No to the interactive question.
With `--install`, `--check-updates` or `--no-check-updates` answers the update question below and stores the answer;
`--quiet` alone leaves `check_updates` as it is.

Hand-off to a running window: the second launch sends its arguments as `key=value` lines whose first line is
`v=1` (`cli::PROTOCOL`). A running window answers 1 when it takes them and 0 when the version differs; the new
launch then opens its own window, so a folder is never dropped between two versions. A payload without a `v=`
line (rexplorer up to 0.1.4) is accepted. The version goes up only when a line changes meaning.

### Stability and deprecation

From 1.0 rexplorer follows semantic versioning: a patch release only fixes bugs, a minor release adds features
without breaking the frozen command line, the `settings.ini` keys or the hand-off to a running window, and
only a major release may break them.

A deprecated flag, settings key or hand-off field keeps working for two minor releases or six months after the
release that deprecates it, whichever is longer. The release notes announce the deprecation and the earliest release
that removes it. Removal also waits for the next major release for anything frozen above.

Settings files carry a format version, now 1: `format=1` under `[general]` in `settings.ini` (it covers `[keys]`),
under `[theme]` in each `themes\*.ini`, and as the first line of `session.txt` and `folders.txt`. A file without one
is format 0 (0.1.x) and is read as is; the first start of a format-1 build adds the one `format=1` line to
`settings.ini` and each theme and changes nothing else. Keys and sections rexplorer does not know are kept when it
writes these files. A file from a newer format is read for the keys this build knows: `settings.ini` and themes
from a newer format are never rewritten whole, and `session.txt` and `folders.txt` keep the newer number and the
lines this build cannot read. The contract: a new format only adds keys and never changes what an existing key
means. `icons\<name>\` has no version: its PNG file layout is the format.

### Install

Releases ship two zips, `rexplorer-<version>-x64.zip` and `rexplorer-<version>-arm64.zip` (arm64 is cross-compiled;
the release job smoke-tests it on a Windows 11 arm64 runner before publishing). From 1.2.0 on, releases also ship the two
exes on their own, `rexplorer-<version>-x64.exe` and `rexplorer-<version>-arm64.exe` (the same bytes as in the zips),
for the update notice's Update now. `SHA256SUMS.txt` lists the zips and the exes, the zipped exes with their folder
(`rexplorer-<version>-x64/rexplorer.exe`); check a download with `Get-FileHash <file>` against it. The build
provenance of each of these files is attested (`gh attestation verify <file> --repo CodingDiego/rexplorer`); none is
code-signed. A winget package
(`CodingDiego.rexplorer`) is submitted to microsoft/winget-pkgs (pull request 511118) and not published yet. Until
the exe is signed, Microsoft Defender SmartScreen stops a `winget install` of it with "Windows protected your PC"
(seen on a hosted Windows Server 2025 runner on 2026-12-19): the prompt has to be answered (More info, then Run
anyway; not tried there), and an unattended install waits for that answer ([#63](https://github.com/CodingDiego/rexplorer/issues/63)).

Releases from 1.4.1 on also ship `rexplorer-setup-<version>-x64.exe` and `rexplorer-setup-<version>-arm64.exe`: the same
bytes again, under a name that opens the setup window (`crates/app/src/setup.rs`) when started without arguments.
`rexplorer --setup` opens it from any copy. Its check boxes are "Make rexplorer the default file manager" (off), "Copy
my Windows Explorer settings" (on for a new install), "Look for new versions" (as the profile says; off by default) and
"Open rexplorer when setup finishes" (on). Install runs the `--install`, `--import-explorer` and `--register` steps
described below without their questions; a step that fails says why and leaves the window open. Over an installed copy
the first box shows whether rexplorer is the default, and clearing it gives folders back to Explorer. The install
folder is fixed. Exit codes: 0 done, 1 a step failed, 2 closed without installing.

Installing and making rexplorer the default file manager are two separate steps. Three scripts in `scripts\`
(Windows PowerShell 5.1; no administrator prompt: rexplorer installs per user, under `HKCU` and `%LOCALAPPDATA%`, and
running them elevated would only hand user-writable files rights they should not have):

| Script | What it does |
|---|---|
| `install.ps1` | The standalone install: rexplorer as a normal program. Windows Explorer still opens folders. |
| `master-install.ps1` | `install.ps1`, then makes rexplorer the default file manager (`--register`), after saving the keys it changes to `%LOCALAPPDATA%\rexplorer\backup\explorer-keys-<date>.reg`. |
| `restore-explorer.ps1` | Puts Windows Explorer back without needing a working rexplorer.exe (see "Go back to Explorer"). |

```
powershell -ExecutionPolicy Bypass -File scripts\install.ps1
powershell -ExecutionPolicy Bypass -File scripts\master-install.ps1
```

`install.ps1` builds `target\release\rexplorer.exe` if missing, runs `rexplorer.exe --install` (which asks first and
offers Roll back if it fails), then asks whether to import your Windows Explorer settings (Y/n, default Y;
`-ImportExplorer` answers yes and `-NoImport` no, without asking). Before a new install (not over an installed copy) it
asks whether rexplorer should look for new versions (y/N, default N; `-CheckUpdates` and `-NoCheckUpdates` answer
without asking) and passes the answer to the exe. It ends with where rexplorer is installed, how to
start it, make it the default and uninstall. `-Exe <path>` installs another build; `-Uninstall` reverts. All three
take `-Quiet` (no question at all, no dialog from the exe; no import unless `-ImportExplorer`), `-WhatIf` (shows what
would run, changes nothing), and the test overrides `-InstallDir`, `-RegBase`, `-ProgramsDir` and `-StartupDir`.
Exit codes: 0 done, 1 failed, 2 cancelled.

The import is `rexplorer.exe --import-explorer [--overwrite]`, which you can run any time (`--quiet` leaves out its
report, and the exit code says whether it worked). It only reads Explorer's
values and sets these keys of the active profile in `settings.ini` (comments, line endings and spacing kept; a key
already there changes in place, a new one goes to the top of the profile's section):

| Explorer value | rexplorer key |
|---|---|
| `Advanced\Hidden` (1 show, 2 do not) | `show_hidden` |
| `Advanced\HideFileExt` | `show_extensions` (inverted) |
| `Advanced\ShowStatusBar` | `show_status` |
| `Advanced\ShowPreviewHandlers` | `preview_handlers` |
| `Advanced\AutoCheckSelect` | `item_checkboxes` |
| `Advanced\ShowSuperHidden` | `show_protected` |
| `Advanced\UseCompactMode` | `compact_view` |
| `Advanced\IconsOnly` | `never_thumbnails` |
| `Advanced\ShowInfoTip` | `item_tips` |
| `CabinetState\FullPath` | `full_path_title` |
| `Advanced\LaunchTo` (1 This PC, 2 Home, 3 Downloads) | `start` |
| `ShowRecent`, `ShowFrequent`, `ShowCloudFilesInQuickAccess` | `show_recent`, `show_frequent`, `show_cloud_files` |
| `ShellState` flag "double-click to open" | `single_click` (when it is off) |

A value Windows has not written (common: LaunchTo, ShowPreviewHandlers, ShowRecent) imports nothing. A key is only
set while the profile still has rexplorer's default for it; `--overwrite` replaces the others too. Before the first
change it copies `settings.ini` to `settings.ini.bak-<yyyy-mm-dd>` (`-2`, `-3`... when that
name exists, so an earlier backup is never overwritten or reused), and a message box lists what was imported, what
was skipped and why, and the backup file it wrote. If the backup or the write fails, it says so and exits with code 1. Uninstalling does not undo an import: your
settings stay.

Without the scripts, from a terminal, no elevation:

```
cargo build --release
target\release\rexplorer.exe --install
%LOCALAPPDATA%\Programs\rexplorer\rexplorer.exe --register
```

`rexplorer --install` (or the Settings button > **Install rexplorer...**) is the standalone install. It copies the running exe to
`%LOCALAPPDATA%\Programs\rexplorer\rexplorer.exe`, adds a Start menu shortcut and an entry in Settings > Apps
(`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\rexplorer`: DisplayName, DisplayVersion, Publisher,
InstallLocation, DisplayIcon, UninstallString `"<dir>\rexplorer.exe" --uninstall --quiet`, NoModify and NoRepair).
It writes no folder, drive or other association key and adds no Startup helper: Windows Explorer still
opens folders, and rexplorer is a program you start yourself. Everything it created is listed in
`%LOCALAPPDATA%\Programs\rexplorer\install.txt`. Running it again updates the copy (a running copy is renamed to
`rexplorer.old`, deleted at the next start). It asks first and exits with code 2 if you answer No; a new install's
question also has a **Look for new versions** box, unchecked, which stores `check_updates` in the profile rexplorer
starts with (an update over an installed copy does not show it and leaves the setting as it is). If it fails
partway, a dialog offers **Roll back**, which restores every value (of any registry type), key and file it had
changed to what was there before, or **Keep changes**, which you can still undo with `--uninstall`.

Uninstall: Windows' Settings > Apps > rexplorer, the Settings button > **Uninstall rexplorer...**,
`%LOCALAPPDATA%\Programs\rexplorer\rexplorer.exe --uninstall`, or `powershell -ExecutionPolicy Bypass -File scripts\install.ps1 -Uninstall`. It always gives folders
back to Explorer first (as `--unregister` does), then reverts what install.txt lists: the Apps entry, the keys install
created once they are empty, the shortcut, the copy (if it is running it moves to `%TEMP%`, deleted at the next
start), a leftover `rexplorer.old`, and the folders install created, if they are empty.

### Make it the default file manager

`rexplorer --register` (or the Settings button > **Make rexplorer the default file manager...**, or `master-install.ps1`) points
Windows' entry points for folder windows at the installed copy, whichever copy runs the command (without an install
it refuses and changes nothing). It replaces Explorer's folder windows and the desktop's right-click menu: the desktop itself, the
taskbar and the Start menu stay Explorer.

| Entry point | After `--register` | How |
|---|---|---|
| Opening a folder or drive from the desktop, a shortcut, another program's "open folder" (`ShellExecute` of a folder) | rexplorer | `HKCU\Software\Classes\{Folder, Directory, Drive}\shell\open\command` = `"<exe>" "%1"` |
| Win+E, the taskbar's File Explorer icon, Start's "File Explorer" | rexplorer, at the start place (Home) | `HKCU\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\{open, opennewwindow}\command` = `"<exe>"` |
| Right-click, Shift+F10 or the Menu key on the desktop | rexplorer's menu | `<Startup>\rexplorer desktop menu.lnk` runs `rexplorer --desktop` at sign-in; `--register` also starts it |
| Programs that call `SHOpenFolderAndSelectItems` (Chrome-style "Show in folder") | rexplorer, the files selected | Windows looks for a window at the folder in its window list (`IShellWindows`), where each rexplorer window is listed at its active tab's folder while rexplorer is the folder handler; with none there it starts the folder handler (first row) and waits for its window |
| Programs that start `explorer.exe` themselves, by name or full path (`explorer.exe <folder>`, `explorer.exe /select,<file>`) | still Explorer | not taken over. Versions up to 1.5.0 wrote `HKCU\Software\Microsoft\Windows\CurrentVersion\App Paths\explorer.exe` for the first form, without effect (Windows finds `explorer.exe` in its own folder); `--unregister` and `--uninstall` still remove it |
| The desktop itself (icons, wallpaper), the taskbar, Start, other programs' Open / Save dialogs, Explorer windows already open | still Explorer | untouched |

Each command key also gets an empty `DelegateExecute` value, which stops Windows from using Explorer's own handler.
`--register` refuses, changing nothing, when another program already overrides one of these keys. It asks first
(listing the keys), journals each change and lists what it created in
`%LOCALAPPDATA%\Programs\rexplorer\takeover.txt`; a failure offers Roll back like install.

### Go back to Explorer

- **rexplorer starts:** the Settings button > **Give folders back to Windows Explorer...**, or `rexplorer --unregister`. It reverts
  what takeover.txt lists: the values that still name rexplorer (a value another program has written since is left
  alone), the keys it created once they are empty, and the desktop helper's Startup shortcut (closing the helper).
  rexplorer stays installed as a program. Without a takeover.txt (an older build's `--register`) it removes the same
  keys from its fixed list, only where they name rexplorer.
- **rexplorer will not start, or the install is broken:** `powershell -ExecutionPolicy Bypass -File
  scripts\restore-explorer.ps1`. It needs no working exe: it closes the rexplorer processes that run from the install
  folder (no other process), reverts takeover.txt and install.txt when they exist, then goes through the fixed list of
  keys rexplorer can write (kept in step with `known_keys()` in `install.rs` by a test) and removes only values that
  point at rexplorer, and the Startup shortcut. `-RemoveProgram` (automatic when rexplorer.exe is already gone) also
  removes the exe, the Start menu shortcut and the Apps entry. It is safe to run twice and when nothing is installed.
- **After a master install:** `reg import %LOCALAPPDATA%\rexplorer\backup\explorer-keys-<date>.reg` puts the saved
  keys back exactly as they were.

The Explorer shell that is already running may keep the old registration until you sign out and back in.
`restore-explorer.ps1 -RestartShell` restarts `explorer.exe` instead, but only when no Explorer window and no file
copy is open (off by default). If rexplorer keeps crashing, the crash guard above opens Explorer, and
`C:\Windows\explorer.exe` from Win+R always works.

Nothing touches HKLM and nothing needs elevation: all of it is per-user under HKCU and `%LOCALAPPDATA%`. Started
from an administrator's terminal on a PC with User Account Control on, these commands and the setup window run again
without those rights, for the account signed in to Windows, and the exit code is still theirs; where that cannot be
done they change nothing and exit with 1. SECURITY.md lists what this does not cover.

### The desktop menu

Explorer is the Windows shell (taskbar, Start, desktop) and keeps running: rexplorer never replaces that process.
`rexplorer --desktop` is a small helper (one per sign-in) with low-level mouse and keyboard hooks. A right-click that lands on
the desktop's icon list is taken from Explorer and answered with rexplorer's menu, built like the file list's: on
an icon, the shell's verbs for the selection (an unselected icon is selected first, a selected one keeps the
selection, as in Explorer); on the background, View (icon sizes, Auto arrange, Align to grid), Sort by, Refresh and
Paste, then the shell's background verbs (New, Display settings, Personalize and installed extensions). Shift+right-click
adds the extended verbs. Shift+F10 and the Menu key on the focused desktop open the same menu, at the first selected icon.
Right-dragging icons stays Explorer's: once the pointer leaves the drag box, the press is replayed to it. Everything
else, a right-click on any other window included, passes through untouched.

The helper reaches Explorer's desktop view through `IShellWindows` (as Explorer's own tools do) and reads the icon
under the cursor through the list's accessibility object. `--unregister` and uninstall close it and remove the
Startup shortcut. To turn it off and keep the rest, delete `rexplorer desktop menu.lnk` from the Startup folder (`shell:startup`) and
end `rexplorer.exe --desktop`.

### Files under `%APPDATA%\rexplorer`

`settings.ini` and `themes\*.ini` are written with defaults on first run, then yours to edit. A new profile has
no bookmarks (Quick Access already brings the known folders); one written by an earlier version keeps its start
folder and its Desktop / Downloads / Documents bookmarks (right-click them in the sidebar to remove them). Where
Home does not exist (older Windows), the default start is This PC. Lines starting with `;` or `#` are comments.

```ini
[general]
profile=default                  ; the active profile

[profile default]
start=shell:::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}   ; where a launch without folders, and a new tab, start: Home
theme=dark                       ; a file name in themes\ without .ini, or system to follow Windows
view=details                     ; details | small | medium | icons | thumbnails | extra-large | list | tiles | content (the view segment writes it back here)
show_tree=false                  ; the folder tree, right of the sidebar
show_preview=false
tree_width=220                   ; sidebar and tree width (each), 96-DPI pixels
preview_width=360
bookmark.Repos=C:\src           ; bookmark.<label>=<target>: sidebar Favorites, palette, More > Quick access
```

`themes\<name>.ini` holds one `[theme]` section; missing keys fall back to the built-in dark or light theme
chosen by `dark` (the built-in dark theme shown):

```ini
[theme]
dark=true
mica=true                        ; Mica backdrop where Windows supports it
background=#1E1E1E               ; colors are #RRGGBB; the frame: tabs, header, sidebar, status bar, title bar
surface=#262626                  ; cards and fields: the list, the preview, the path bar, the search field
text=#F2F2F7
secondary_text=#98989D           ; section titles, column titles, the status bar, chevrons
accent=#0A84FF
selection=#21374D                ; selection pills (the built-ins mix 18% accent into the surface)
border=#2F2F2F                   ; kept for themes; nothing draws border lines any more
icon_theme=default               ; optional: a folder under icons\
font=Segoe UI Variable Text
font_size=10                     ; points
```

The built-in light theme is `background=#F5F5F7`, `surface=#FFFFFF`, `text=#1D1D1F`, `secondary_text=#6E6E73`,
`accent=#0A84FF`, `selection=#D3E9FF`. A theme file without `surface` but with `background` uses the background for
the cards (flat, as before). A `light.ini` / `dark.ini` still holding an earlier version's unedited defaults is
rewritten with the current ones at startup; edited files are left alone.

Icon themes: `icons\<name>\` holds PNGs named by extension (`rs.png`, `pdf.png`...) plus `folder.png` and
`file.png` (the fallback for unknown extensions); the details view draws them, at the small-icon size, instead of
the system icons, for folders, archive members and search results alike. A folder whose name ends in a themed
extension (a zip, a folder to the shell) gets that extension's PNG. PNGs are decoded on first use, so a theme of
hundreds costs nothing at startup. `icons\default` is written on first run: `folder.png` and `file.png` in the
theme's accent. Only while a theme sets `icon_theme=default`, the app also exports, in the background (about ten
seconds), Windows' own 48 px icon for every extension registered on the machine that has an icon of its own (about
560 here; `system-icons.txt` lists them and marks the export done; delete it to pick up extensions registered
since). The export never overwrites a PNG, so edit or replace any.

Opening-app icons: a file type Windows registers without an icon of its own shows Explorer's blank page (`.ps1` on
a machine whose PowerShell file type was never registered, `.py` or `.md` opened with an editor that registers no
icon). rexplorer shows the icon of the app that opens it instead, as Finder and Nautilus do, in every view, in search
and archive rows and in the exported theme. The app comes from the shell's "open" association; a registered path
that no longer exists (a WinSxS copy removed by a Windows update) is searched by name on PATH. A type with neither
an icon nor an opener keeps the blank page.

Written by the app: `session.txt` (`tab=` lines, `active=`, `view=`, `tree=` / `sidebar=` / `preview=` as 0 or 1,
the pane widths; saved within 2 s of each change and on exit; a search tab is saved as its folder), `recent.txt`
(palette history), `home_hidden.txt` (the Home rows Delete hid), `window.txt` (placement), `folders.txt` (each folder's view, sort, group, columns and widths;
at most 500 folders). A first run, or `--profile`, takes view and panes from the profile;
later runs from the session. A session written before the sidebar existed (no `sidebar=`) opens with the sidebar.
`rexplorer.log`: one timestamped line per drag that applied nothing, per UI-thread hang (`hang: UI thread blocked
N s in <operation> (<message>)` after 5 s, then `answered again after N s`; nothing is killed) and per panic; debug
builds also log `slow: <message> to <class> took N ms` for any message over 50 ms. It holds no file paths and starts
again past 64 KB. `update-check.txt`: the update check's cache (below).

Crash reports stay on this PC, in `%LOCALAPPDATA%\rexplorer\crashes`: a minidump `rexplorer-<unix time>-<pid>.dmp`
per crash, and a short `.txt` beside it. A panic writes the `.txt` at once (version, message, backtrace). A native
crash writes a small `.seh` record at the moment of the crash, and the next start (usually the automatic
`--recover` one) turns it into the `.txt`: version, exception code and name, address, module and offset when known,
thread and UTC time. While rexplorer runs, one empty `.seh` file sits in the folder; it is removed at the next
start. The newest 10 dumps are kept, each with its `.txt`; older ones go at startup. Nothing is ever sent. After a
crash the recovered window offers to open that folder; to report a crash, attach the `.txt` and the `.dmp` to an
issue or a private security advisory on GitHub (see `SECURITY.md`, "Sending a crash report").

Update check:
rexplorer makes update requests only when you ask (Check for updates, its Try again, and installing a version it found: the notice, the Settings button's Install entry, or Download and install), or once a day at startup if you turned the daily check on; only to GitHub, and it sends nothing but its name and version.

- **Check for updates...** (Settings button) asks once, there and then, and opens the Updates window with the answer: up
  to date, a newer release, this copy is newer than the latest release, GitHub could not be reached, GitHub is limiting
  requests from this network (and until when), or an answer that was not understood. It does not turn the daily check
  on. The window blocks nothing; Esc closes it.
- The daily check (`check_updates=true` in the profile: Settings button > Check for updates automatically, Folder
  options > General, the question a new `--install` asks, or `--check-updates`; off by default) asks at most once a day,
  at start (windows started in the same instant can each ask), and opens no window. Turned off, it makes no further request, though a notice
  already on screen stays until rexplorer restarts.

Each check is one HTTPS GET to `api.github.com/repos/CodingDiego/rexplorer/releases/latest`. It sends only
`User-Agent: rexplorer/<version>` (no cookies, credentials or ids), follows no redirect, reads at most 1 MiB and takes
only the release's version (digits and dots) from the answer. WinHTTP uses the system's automatic proxy settings, so
on a network with proxy auto-discovery Windows may look one up. The answer is cached in `update-check.txt` (its time
is the last check, its text the version found; delete it to check at the next start). A failed daily check is silent
and waits a day too, and a window left open for days checks again only at its next start.

A newer version shows on the right of the status bar and as an entry in the Settings button's menu; the Updates window
offers the same with **Download and install**, or **Open release page** where this copy cannot install it. In the
installed copy (`%LOCALAPPDATA%\Programs\rexplorer`) it reads "rexplorer X is out: click to install it"; nothing is
downloaded until that click. The click first asks, No by default: the file is not code-signed. No leaves the notice as
it was. If the installed copy is already X or newer (updated another way since the check), the click says it is
installed instead of downloading. Yes makes three HTTPS GETs, same User-Agent, no cookies or credentials, to
`github.com/CodingDiego/rexplorer/releases/download/vX/` (the path built from the version's numbers): `SHA256SUMS.txt`
(at most 64 KiB), this build's `rexplorer-X-x64.exe` or `rexplorer-X-arm64.exe` (at most 64 MiB) and
`rexplorer-X.sigstore.json`, the build's attestation. GitHub redirects them to its download host; one redirect is
followed, over HTTPS and to GitHub's own hosts only, and a longer file is a failure, not a cut. The exe must be listed
exactly once in `SHA256SUMS.txt` (strictly read: a malformed line or a file listed twice refuses the whole list), its
SHA-256 (Windows' BCrypt) must match in full, and it must be an exe for this PC's architecture. The attestation must
prove that this repository's release workflow built exactly that exe at that version's tag (`SECURITY.md` says what
that proves and what it does not). Each GET ends as a failure after 10 minutes, however slowly the bytes come. Then
the exe is written to a new folder `rexplorer-update-<pid>-<n>` inside the install folder (only this user can write
there, unlike a shared temp folder), held open against changes and hashed again, and run from that folder, its working
directory too, as `rexplorer.exe --install --quiet`, which replaces the installed copy as `--install` does (on a
failure it tries to roll back; the `check_updates` setting stays). The folder is deleted afterwards (one left by a
rexplorer closed mid-update goes at the next start) and the notice says "rexplorer X is installed: restart rexplorer
to use it"; nothing restarts by itself. On a failure the notice names the reason and a click opens the Updates window,
which says what happened. A failed download or verification runs nothing. After a failed verification the window has
only Close, no link to the files and no other way to install them; a new check starts over. After "the installer
reported an error or did not finish" (no end within 5 minutes; it may still finish) what it changed is not known, and
Try again starts over. A release without one of these files counts as a failed verification. Every result is one line
in `rexplorer.log`, with the reason a verification failed. No failure opens the release page: only a copy that cannot
update itself (run from anywhere else, elevated, or with an installed version it cannot read) has the window's **Open release page** button, and its notice
opens that window.

The exe carries a manifest (`crates/app/app.manifest` and the Common Controls 6 dependency, `crates/app/build.rs`):
icon views and the themed controls need Common Controls 6, it declares Windows 10 and 11, and it is `longPathAware`,
so paths over 260 characters work where Windows' LongPathsEnabled policy is on. The icon is rexplorer's own:
`python -I scripts/make-icon.py` regenerates `crates/app/app.ico`, and `build.rs` compiles `app.rc` (the icon and
the version resource) with the newest Windows SDK `rc.exe` it finds. Without the SDK the build warns and skips both.

### Smoke test

`scripts\headless.ps1 <script> [options]` runs either script below on a hidden desktop, so no window appears or takes
the focus while you use the PC (checks that need the real desktop are skipped there).

`scripts\smoke.ps1` drives the release exe: startup, the 100k-file folder (`%TEMP%\rexplorer-bench`, populated
in about 300 ms from process start), columns, keyboard navigation, live update, the not-found fallback (error,
no Explorer window), the Explorer hotkey, tabs, the single-instance hand-off, first-run settings, `--help`,
placement, the tree (opened from More > Folder tree), settings-menu (the Settings button's menu: its
entries, the keyboard, that More no longer has them, Check for updates automatically and what it says, Folder options,
About and Settings folder from there; a fresh `update-check.txt` keeps it from asking GitHub), update-check-off (a new
profile starts without an update check: no `update-check.txt`, which is written before any request), the preview, home-preview (the pane on Home with a row
selected: the window stays alive), the views, a RAR5 archive (open, enter a
directory, go back up), a search in the 100k folder (typed into the search box), `--search` from the command line,
the look (the sidebar is there, the list card's corner pixels are the frame color and its inside is not, a click
on the Downloads row navigates, Ctrl+B hides the sidebar), Home (a first run without folders shows it, and it is the sidebar's first row), the
shell-built sidebar (a Recycle Bin row in Favorites, a C:\ row under This PC), the loading state (a click on
Network shows its name and "Loading…" within 150 ms, then the emptied list), and pins (Ctrl+D on a temp folder puts
it in Quick Access, its sidebar row's Unpin from Home takes it out; the test always unpins, so Quick Access is left
as found), the command bar (Cut is disabled with no selection; after Home in a temp folder Cut, Copy, Rename and
Delete are enabled; a Copy click enables Paste; a Paste click adds the copy), the Home page (a first run shows
RexHome with tiles and rows and the list hidden; a click on the C:\ row brings the list back) and the View menu
(a View click opens a popup menu that Escape closes), home-open (a file added to Recent with `SHAddToRecentDocs`
under `%LOCALAPPDATA%\rexplorer-smoke`, with an extension registered in HKCU for the check only, is found on Home
and Enter opens it; afterwards it is removed from Home, the Recent shortcut, the keys and the files are deleted),
remove-bookmark (a scratch profile's bookmark row, removed through its popup, leaves the sidebar and settings.ini),
share (Share is enabled with a file selected and its click brings the share sheet to the foreground; WM_CLOSE
closes it), menu-share (the same sheet from Share in a file's menu), send-via-bluetooth (the entry in a file's menu only, its picker, Escape; nothing is sent), access-denied (`C:\System Volume Information` shows "Access denied: ..." within 3 s), fit (with the
text size forced to 225 % through `REXPLORER_TEXT_SCALE`, read only for tests, Folder options, Connect and the
palette lie inside the monitor's work area and each dialog's OK button comes into view by scrolling), crash-recovery
(`REXPLORER_CRASH_AFTER_MS`, read only for this, raises an access violation; within 6 s a `--recover` process
shows the same folder), dnd (a real `SendInput` drag of a file row onto a folder row moves the file; the file
is moved back whatever happens), list-hover (the row under the real pointer is filled as one and is the only one lit; it goes
plain when the pointer moves below the rows, when the list scrolls and when another window comes to the front),
selection-inactive (the selected row pales and loses its focus ring while another window is in front, and gets both
back), handoff (with one instance running, a second launch with a folder, timed from the
script's process creation to the new tab's title: under 300 ms, 36-78 ms measured), install-scratch (`--install`,
`--register` by the installed copy, then `--uninstall`, with the undocumented `REXPLORER_INSTALL_DIR` /
`REXPLORER_REG_BASE` overrides pointing at a scratch folder and `HKCU\Software\rexplorer-test\<pid>`: both questions
are answered Yes, the install's (a task dialog, not read) with its Look for new versions box ticked, which must leave
`check_updates=true` in the scratch profile; the register question's text is checked; after the install only the copy, install.txt, the Start menu shortcut and the Apps
entry exist (no association key), after `--register` the five command keys (no App Paths key) and the desktop helper's
Startup shortcut appear, then all of it is gone, the scratch key included; the real keys, Start menu and
Startup folder are never written), setup (the setup window under its release file name, on the same scratch places: Cancel
writes nothing, Install applies the ticked options, a second run shows and reverts them), install-scripts (`master-install.ps1 -Quiet -NoCheckUpdates` then
`restore-explorer.ps1 -RemoveProgram -Quiet` on the same scratch places: the install, both shortcuts, the folder keys,
a `.reg` backup and `check_updates=false` in the scratch profile appear, then nothing of them is left) and explorer-args (`/select,<file>` selects it; `/e,<dir>`, `<dir>\`,
`/zzz /e,<dir>` and `/idlist,:0:0,<dir>` open it; no Explorer window). `-Only <regex>` runs the matching checks. The whole run uses a scratch `APPDATA` and
`LOCALAPPDATA`, so the user's settings, window placement and open rexplorer window are never touched;
`REXPLORER_INSTALL_DIR`, `REXPLORER_REG_BASE`, `REXPLORER_PROGRAMS_DIR` and `REXPLORER_STARTUP_DIR` point at
scratch places for the whole run. The checks drive the app with `WM_COMMAND` posted to its own window instead of
keystrokes; the dnd drag is the only real input, sent only after 5 s without keyboard or mouse input, and it is let
go over rexplorer if the foreground leaves it. The clipboard is saved and restored around the command bar check.
`-Hosted` (implied on the hidden desktop of `scripts\headless.ps1`, and used for the arm64 exe in the release job)
SKIPs the checks that need a desktop someone could be using: perf and handoff (timings for a
known machine), explorer-hotkey (a window in the user's Explorer shell), share, menu-share and selection-inactive (the foreground),
and dnd and list-hover (real input). CI runs everything but perf and handoff on its hosted x64 runner, real input included. `pin`, `home-open` and `send-to-lnk` change this user's Quick Access, Recent
list, file classes and SendTo folder, so they SKIP unless `-UserState` is given. The `accessibility` check walks the MSAA tree of
every visible child window on Home and in a folder with the preview pane on, and fails on any unnamed focusable or
interactive object (scroll bars and the embedded Explorer view are excluded, each with its reason; a build with one
name blanked on purpose fails it with 12 objects listed). `accessibility-uia` reads positions ("3 of 12"), the
command palette's rows and a Home tile's second line through UI Automation, and checks that each sidebar row is an
MSAA object of its own (where NVDA reads its position, through IAccessible2). `network-places` runs on CI only (it
looks up a host that does not exist and maps a drive letter). The script exits 1
on any FAIL, and with `-NoSkip` also on any SKIP (the release run: `-NoSkip -UserState` on an interactive desktop).

`scripts\soak.ps1 [-Minutes 60]` drives one rexplorer for that long (default 10, a harness check) through
navigation, preview, thumbnails, tabs, search, copy and paste while it churns files itself, and samples GDI and USER
objects, handles, threads and private bytes every 30 s to a CSV in `%TEMP%`. After a warm-up it fails when the
median of the last fifth exceeds the median of the first fifth × 1.05 plus a slack (GDI 50, USER 50, handles 200,
threads 10, private 50 MB). GDI is also allowed one object per paste made between those two windows (the CSV's
`copies` column), because the Windows copy engine leaks about one per copy in any process. Do not use the clipboard
during a run. It prints how many navigations, tab switches, searches, previews, thumbnail views and file operations
it made, and fails under 5 rounds a minute (`-MinIterations`). The release run is one hour (a leak grows with the
operations, not the clock: about 400 rounds); the weekly and manual GitHub workflow "Fuzz and soak" runs that hour.

`scripts\budgets.ps1` fails when a median is over budget: start to the window's first paint ≤ 400 ms, the 100k-file
folder listed (the load finished and the list holds every file) ≤ 400 ms, idle ≤ 0.5% of a core (`-Focus` for the
focused idle budget); about twice what `scripts\bench-results.md` records, so pass looser values on a slower machine.
It reads window properties the app sets on its main window: `rexplorer.painted` (tick count of the first paint),
`rexplorer.loads` (finished folder loads) and `rexplorer.loadtick` (tick count of the last one). It also fails on
more than 1 reload a second while files churn in the shown folder (`-ChurnPerSec`) and on a UI-thread message over
100 ms in its session (`-UiMs`, from `rexplorer.slowest`). CI runs it on every pull request with `-StartMs 2000
-ListMs 2000 -IdlePct 3 -ChurnPerSec 1 -UiMs 1000`, a tripwire, not a performance claim. It shares
`%TEMP%\rexplorer-bench` with the smoke test and creates it when missing.

`scripts\ftp-check.ps1` starts `scripts\ftp-server.py` (a read-only FTP server on 127.0.0.1; Python 3 on PATH) and
checks FTP browsing on a copy of the exe with a scratch profile, by window messages: listing, a subfolder, Up, a
refused login, a file copied out by the shell, and that the password is never shown or saved. It exits 1 on any FAIL.

Fuzzing: `fuzz\` holds one cargo-fuzz target per parser (settings and themes, language files, session and folders
files, archive names, the command line, the search box, the update check's answer); `fuzz\README.md` has the
commands (nightly and `cargo-fuzz`). The "Fuzz and soak" workflow fuzzes every target for three minutes a week, with
`--sanitizer none`; pass the same flag to reproduce a crash it uploads.
`smoke.ps1 -Screenshots` also writes `docs\screenshots\dark.png`, `light.png` and `home.png` (rendered with
`PrintWindow`, so nothing else on the screen is captured). home.png shows the machine's own Quick Access; the file
rows and the tile subtitles that are paths are pixelated (1/12 and back, nearest neighbor), at rects Home reports
through WM_APP+0x54.

### Known gaps

**[docs/EXPLORER-PARITY.md](docs/EXPLORER-PARITY.md) is the full checklist against Windows Explorer**: every
behaviour marked WORKS, BROKEN, UNVERIFIED, PARTIAL or MISSING. On 2026-12-28: 179 rows, 159
proven on the exe (since 2026-11-11, most with a real keyboard and mouse, some by window messages; each note
says how), 3 more on a scratch install base, 5 UNVERIFIED and 12 PARTIAL. Dragging into Edge and VS Code was proven on 2026-11-12
and into WhatsApp on 2026-11-14 ([#75](https://github.com/CodingDiego/rexplorer/issues/75)). High contrast, the light / dark
live switch and FTP browsing (not copying or uploading from rexplorer's window) were proven on 2026-11-13. PARTIAL: Text size and per-monitor DPI (fixed after the live
test found Folder options off the screen at 225 % and list icons that kept their size after a scale change; 200 %
and 250 %, drags between monitors of different scales and Text size 225 % applied by Windows' Settings were then
shown on hosted runners with a virtual 4K display, [#121](https://github.com/CodingDiego/rexplorer/issues/121), not seen by a person on a physical display), screen readers (the data is there and
NVDA's speech log on a hosted runner has it; nobody has listened), MTP phones, OneDrive placeholders and the desktop icons view (`--desktop-icons` shows the
desktop and follows it; its rename, delete, undo, menu and kept icon places were run by window messages on a test folder, a drag with a real mouse and drops from other programs were not; it looks up every icon in one go, about 1 s at its start and 0.2 s after each change for the 36 items of the one desktop measured), Send via Bluetooth (never tried with a real device), the default folder handler (folders opened in rexplorer on two hosted Windows images with it registered, and a real Win+E on one of them; not proven on Windows 11 build 26300), and four more that are only partly proven: the reopen
after a restart for an update (not run through a real update), Continue in the "You don't currently have
permission" question and a share's sign-in box, Restore all items on a real Recycle Bin, and the sidebar's touch
panning. Still UNVERIFIED (built, not proven on the exe): icon overlays on
OneDrive files, Run as administrator and the elevation dialogs, Empty Recycle Bin, and the shell's own entries such as
Extract All, Eject and Map network drive. Narrator
was never tried; NVDA only through its speech log on a hosted runner.

Open in 1.6.0:

- Ctrl+Z after a cancelled folder copy leaves the partial folder: undo never deletes what it cannot prove it made.
- Tearing out a Home tab once landed in the other rexplorer window instead of a new one (1 of 2 tries). A release
  on that window's invisible resize border counted as inside it, which is fixed; the tear was not run again by hand.
- Only a person can check: MTP devices and OneDrive, Windows settings such as Text size, contrast themes and display
  scale on a physical display (including how the address bar trims long names), Narrator or NVDA by ear,
  Windows 10, and Libraries in an icon view before their
  thumbnails are cached. Since 1.0.0, hosted runners have covered part of the list: the arm64 exe passes the smoke
  test on Windows 11 ARM hardware, install, register and uninstall on a clean machine leave the registry as it was,
  200 % and 250 % scale, drags between monitors of different scales and Text size 225 % were shown with a virtual 4K
  display (#121), and NVDA's speech log was read (nobody has listened; Narrator was never run).
- Update now was tested end to end without the network, never against a real release. The release job checks each
  release's files with the app's own verifier before it publishes; no installed copy has yet updated itself
  through the attestation check.
- Send via Bluetooth was never tried with a real device: the menu entry, the device list and the protocol against
  a test receiver were run, the radio path was not.
- Install commands started from an administrator's terminal: the hand-over to the signed-in account is covered by
  unit tests only and was never run from an elevated prompt.

The list below holds the gaps of rexplorer's own features.

Language: rexplorer's own text is English, Spanish or Arabic, following Windows; `language=es` (or `en`, `ar`,
`system`) under `[general]` in `settings.ini` chooses, and a `lang\<code>.ini` file of `key=text` lines in the
settings folder overrides or adds a language (a region is written `pt-BR` or `pt_BR`, in any case). A restart applies it. `--help`, argument errors and the install, uninstall and
register messages follow it too (the `cli.*`, `inst.*` and `reg.*` keys). A language file with a `[meta]`
section holding `direction=rtl` lays the window out right to left (mirrored panes, tabs and breadcrumb, right-to-left
reading order, Left and Right swapped in the strips, menus opening leftwards). Arabic is the one right-to-left
translation that ships; its wording was reviewed by a second model (GPT Astra) on 2026-12-18 and corrected, no
person who reads Arabic has checked it yet, and it was seen only on screenshots from a hosted runner.
`crates/core/tests/lang/xr.ini` is a test language for the layout, which was checked on screenshots with it on
2026-11-13.

Known and not fixed: the notifications the system's list view sends the main window (`WM_NOTIFY` from comctl32) are
read through their pointer, as in every Win32 program, so another program running as the same user at the same
integrity level can crash rexplorer with a forged one. rexplorer's own messages no longer trust a pointer or handle
from the sender: worker results (thumbnails and Home icons too) wait in a per-window queue, and the accessibility
request and the custom controls' notifications are read only when rexplorer sent them. The shell's drag image
request is answered through its pointer only once, from Home's own thread, while a drag from Home is starting.
Windows blocks
lower-integrity senders, and a program at the same level could already inject code, so this is a robustness gap,
not a privilege boundary. Undo checks each item again when the shell acts on it; whether the Recycle Bin
confirmation (shown only with "Display delete confirmation" on) comes before or after that check was not tested.
`--register` registers only the installed copy: install first (`--install`), then register from the installed
copy.

Where rexplorer differs from Explorer on purpose: Ctrl+D pins, Ctrl+Shift+E opens Explorer,
F4's list holds rexplorer's recent places rather than Explorer's typed paths, and Alt or F10 focuses the command bar
without access-key hints. Left on the first shown crumb opens the "..." menu, the root's subfolders, as a click
does; the hidden crumbs themselves are not keyboard stops, nor are the tab strip's "+" and close buttons (Ctrl+T
and Ctrl+W do the same).

- Accessibility: while a text or shell-handler preview shows, the preview pane's accessible object lists no child windows, so a pure-MSAA screen reader may not reach
  the text or the handler. A focused toolbar starts again at its first button. In NVDA's speech log the first row of
  the file list is queued twice, 5 ms apart, each time the focus enters the list; nobody has listened whether both are
  heard. The preview pane's caption is not spoken on its own: selecting a file reads the same name, type and size in
  the list, and the caption's lines are there for a screen reader's object navigation. A screen reader that does not bring its own IAccessible2 support into rexplorer's
  process gets no position ("3 of 15") from the item objects; UI Automation clients read it from the annotation.
- Archive members cannot be sorted by column or renamed (unrar only reads archives; F2 says so, the command bar's
  Rename stays disabled). An encrypted .rar asks for its password, which unrar takes in the ANSI code page, so
  characters outside it cannot be used. A multi-volume .rar opens from its first part; a later `.partN.rar` says it
  is not the first part instead of redirecting, and a missing part is reported. Multi-volume sets are tested on
  WinRAR-made fixtures; encrypted multi-volume sets are not covered.
  An archive rewritten during the session with a same-size member can show the old member until the tab closes.
- Index results depend on the index being current and may leave out
  hidden or system files it does not hold.
- Only .rar archives get the archive view (zip is the shell's).
- The embedded Explorer view keeps Windows' own colors, not the theme.
- Home page: its sort is not saved across restarts, and its right-click menu has no Sort submenu; tile subtitles
  are computed from the path, not read from the shell. The Shared pill relies on the shell's undocumented
  `System.Home.Grouping` value 5 (when it is missing, nothing is shared rather than an error). Home keeps listing a
  recent file for a while after the file and its Recent shortcut are deleted (the shell caches it).
- Undo does not cover pastes the shell staged in %TEMP% (zip contents), and cannot bring back a file a Replace
  overwrote; a folder dropped onto a folder of the same name (merged) is not undone; on a share that reports no file
  ids, New, rename and shortcuts get no undo; Paste in the `--desktop` helper has no undo. A pasted or dropped folder
  is recognized by its free name of the shell's form only, not by its content (a wrong claim sends it to the Recycle
  Bin, where it can be restored). Undo of a Recycle Bin restore can hold the window up to 2 s if the bin is slow.
- Text size: fixed or user-set widths do not grow with it. At 225 % the wider sidebar takes width from the list, and
  the arrow of the "Open rexplorer to" box in Folder options stays small (a native control).
- Paths over 260 characters need Windows' LongPathsEnabled policy.
- A settings file from a newer rexplorer format loads without a warning.
- Turning the update check off does not hide a notice already shown until the next start.
- `--quiet` still shows the usage box when the command line itself is wrong.
- Pin to Home on a frequent folder and the pinned / frequent split were tried on one machine only; a folder that
  is both frequent and pinned through another tool shows as pinned.
- The embedded Explorer view and the command palette keep GDI
  window regions, so their corners are not antialiased. A scroll bar redrawn by the system on hover can show a
  square corner until the next paint.
- Share skips selected rows without a local file (on Home, files shared with you live only in the cloud); with
  none left it beeps.
- `ftp://` browsing goes through the shell's FTP folder (present on Windows 11 25H2). `scripts\ftp-check.ps1`
  tests it against a local server: listing, opening a subfolder, Up, a refused login and the password never shown
  or saved. A login that fails shows an error instead of the shell's log-on dialog: put the user and password in
  the Connect dialog. The preview pane shows nothing for an FTP file. Where the shell's FTP folder is missing the
  URL shows the not-found error.
- Small icons of shell folders resolve on the UI thread.
- Cloud file marks (a blue cloud for online-only, a green check for always-kept) come from the file attributes and
  show only in Details and List, and only where the sync app's own overlay is absent; they were never seen on real
  OneDrive placeholders. An online-only file that is downloaded but not pinned shows no mark.
- Run as administrator was never invoked in testing (the consent prompt is the user's to answer).
- The jump list was checked in its file, not on the taskbar. An entry removed from it is left out of the next
  rebuild only; a later one can bring it back.

- Moving a tab to another window carries its folder only, not its Back / Forward history; a tab the other window
  refuses comes back at the end of the strip.
- Right-to-left layout was looked at with the test language and, for Arabic, on screenshots from a hosted runner.
  The Arabic wording was reviewed by a second model (GPT Astra) on 2026-12-18 and corrected; no person who reads
  Arabic has checked it yet. The desktop icons window is not mirrored (it would flip the wallpaper).

Not part of 1.0 (decided, not built):

- FTP beyond browsing. `ftp://` browsing is tested against a local server (`scripts\ftp-check.ps1`), and the
  shell's copy engine copied a file out of it. Copy and Paste from rexplorer's own window, uploads, the preview
  pane, TLS and real FTP servers were not tested, so 1.0 makes no promise for them.

## Benchmark

`scripts\bench-vs-explorer.ps1 [-Runs 7] [-ShotDir <dir>]` opens the same folders in rexplorer and in Windows Explorer's
folder windows, one program after the other, and writes the tables to `scripts\bench-folders.md`. Last run, 2026-12-21:
12th Gen Intel Core i5-12450H (12 logical cores), 32 GB RAM, Windows 11 10.0.26300, Explorer 10.0.26100.6713,
`target\release\rexplorer.exe` (5337 KB, the Visual C++ runtime inside). 7 runs per cell after 1 warm-up (the cell is
median, then min-max), generated folders of tiny `.txt` files under `%TEMP%` (removed afterwards), rexplorer on a
scratch `%APPDATA%`. All 7 runs of every cell reached the folder's whole count in both programs.

| Metric | rexplorer | Windows Explorer | rexplorer / Explorer |
|---|---|---|---|
| First window visible, 200-file folder (ms) | 135 (131-180) | 354 (338-821) | 0.38x |
| Open a 200-file folder (ms) | 230 (217-271) | 1,133 (1,118-1,313) | 0.20x |
| Open a 1,000-file folder (ms) | 231 (218-244) | 1,128 (1,120-1,134) | 0.20x |
| Open a 10,000-file folder (ms) | 273 (256-300) | 1,159 (1,121-1,181) | 0.24x |
| Open a 20,000-file folder (ms) | 351 (307-388) | 1,189 (1,178-1,224) | 0.29x |
| Open a 100,000-file folder (ms) | 742 (733-748) | 1,484 (1,448-1,612) | 0.50x |
| Navigate 200 -> 5000 files in the open window (ms) | 48 (36-55) | 346 (210-366) | 0.14x |
| Private working set after opening 200 files (MB) | 7.1 (6.8-7.5) | 100.3 (100.0-100.9) | 0.07x |
| Private working set after opening 1,000 files (MB) | 7.4 (7.2-7.6) | 100.9 (100.1-101.1) | 0.07x |
| Private working set after opening 10,000 files (MB) | 8.7 (8.4-8.9) | 101.4 (101.2-101.9) | 0.09x |
| Private working set after opening 20,000 files (MB) | 10.6 (10.5-11.1) | 103.7 (103.5-104.7) | 0.10x |
| Private working set after opening 100,000 files (MB) | 23.9 (23.6-24.6) | 122.8 (122.2-123.3) | 0.19x |

Explorer windows hosted by a new explorer.exe process: 35 of 35 measured opens.

Both open times end at the folder's whole count. Explorer draws its first rows before its count is read:

| Files | Explorer first rows (ms) | rexplorer whole folder (ms) |
|---:|---:|---:|
| 200 | 920 (898-1,034) | 230 (217-271) |
| 1,000 | 925 (898-945) | 231 (218-244) |
| 10,000 | 945 (912-978) | 273 (256-300) |
| 20,000 | 974 (959-987) | 351 (307-388) |
| 100,000 | 1,244 (1,138-1,334) | 742 (733-748) |

rexplorer won every row here. To the whole folder it is about 4x to 5x faster up to 10,000 files and 2x at 100,000;
against Explorer's first rows, about 4x up to 1,000 files, 3.5x at 10,000 and 1.7x at 100,000. Most of the gap is the
start: Explorer needs about 0.9 s before any folder shows, rexplorer about 0.23 s. From 200 to 100,000 files
rexplorer's time grows by about 510 ms and Explorer's by about 350 ms, so listing itself is not where rexplorer
wins. Memory is 5x to 14x lower. Explorer's whole-folder and navigation times are late by what reading its count
costs (see the method), so read them as upper bounds. The rows are not equally solid: see the caveats.

Method, the same for both programs (black box, wall clock from a `Stopwatch`):

- **Open**: from starting the program on the folder to the whole folder being listed. rexplorer is
  `rexplorer.exe "<folder>"`, started by the script; the clock stops when its list control (`LVM_GETITEMCOUNT`) holds
  the folder's count, which is set in the same frame as its rows (its list is owner-data, filled once the enumeration
  is done; checked with frame captures: "Loading..." in one frame, count and rows in the next). Explorer is
  `explorer.exe "<folder>"`; the clock stops at the first `PrintWindow` frame of the new `CabinetWClass` window with
  ink (pixels unlike the dominant colour) in the row slots of its folder view (`SHELLDLL_DefView`: 110 px below its
  top, 110 px tall, left 40 %, starting 50 px in, scaled by DPI; rows 4 to 6 at 125 %). Frames taken while the view's
  rect still sits at the client area's top are skipped: Explorer reports that during layout while the pixels are
  drawn lower, and the band would read the column header. That frame is Explorer's "first rows" (the second table). The
  same stopwatch then runs on until Explorer's status bar count (`System.StatusBarViewItemCount` through UI
  Automation) is the folder's: that is its time in the main table, so both programs are timed to the whole folder.
  The count is looked up only once the rows were seen, and the first UI Automation lookup on a fresh window costs
  200-250 ms by itself: the two Explorer times are 203 to 240 ms apart at every size, 200 files included, so that
  gap is mostly the lookup, and Explorer's whole-folder time lies between the two tables' figures. "First window
  visible" stops at the first visible top-level window, before any list.
- **Navigate**: one window per program on the 200-file folder, then sent to the 5,000-file folder. rexplorer: the
  address Edit's text (control id 100, not the search box) is set and its Enter command posted, the clock starts there
  and stops on the list count as above. Explorer: `Shell.Application` `Navigate2` on the window with that handle;
  Explorer creates a new view window per folder, so the first frame with row ink in the new view is waited for (the
  old one is skipped), and the clock stops when the status bar count is the destination's, after a new lookup of that
  element (the run of 2026-10-10 stopped at the rows and gave 166 ms). Both then go back.
- **Memory**: private working set (performance counter `WorkingSetPrivate`) 1.5 s after the list showed the folder.
  rexplorer is its own process. For Explorer it is the process that owns the new window. On this machine every
  `explorer.exe "<folder>"` window opened in a new process (`explorer.exe /factory,{75dff2b7-...} -Embedding`, even with
  `SeparateProcess` = 0), not in the desktop's, so the figure is that whole process, like rexplorer's. Were the window
  hosted by a process that already existed, the script would report its growth over the open instead; the line under
  the table counts which case each open was.
- `-ShotDir` saves one `PrintWindow` capture per program and case, taken after the count check, so it shows that the
  window reached the right folder, not the moment the clock stopped. The row-ink detector itself was checked with
  per-frame captures (two sampler runs, 16 opens and 6 navigations in the last pass): it fires on the first frame
  with rows that passes the layout guard, never on the navigation pane or the column header (which, drawn before the
  rows together with a centred "Working on it..." text, fired it in 3 of 23 sampled opens before the guard existed).
  The guard can skip a frame that already had rows, which made it one frame late in 1 of 16 opens.

Caveats:

- Explorer is partly warm: each measured open starts a new host process, as rexplorer's does, but its DLLs are
  already in the file cache and the shell's broker services are running for the desktop, which helps its open time.
  Its ~101 MB is the cost of a window in its own process; what one more window costs inside an Explorer process that
  already has one was not measured.
- "Rows on screen" is the first usable state, not a finished window. Explorer's rows are painted while its tab strip,
  address bar and command bar are not drawn yet and its status bar mostly still reads 0 items; rexplorer's sidebar is
  still empty when its count lands. On the 20,000-file folder Explorer shows its first rows while still counting
  (how much later its status bar reaches 20,000 cannot be told apart from the lookup's own cost); rexplorer shows no
  rows until its enumeration is done and then all of them at once, so its 351 ms is the whole folder. This favours
  neither program exactly, and it is not a "last pixel" measurement.
- rexplorer renders icons and thumbnails lazily and the shell's per-item data (Date modified, Type, Size) only for
  visible rows; Explorer fills its columns lazily too. Neither clock waits for every cell.
- Explorer's window appears at about 320 ms in some runs and about 750-800 ms in others (the mix varies from run to
  run, which is why "First window visible" swings between 0.2x and 0.45x), but its rows land at about 750-950 ms
  either way, occasionally earlier; in the late case the first frame already has them.
- A `PrintWindow` frame costs about 30 ms, and the first frames of a fresh window up to about 190 ms, so Explorer's open
  times are late by one frame, up to about 220 ms (the frame that first shows the rows is stamped when it
  finishes), and by one more frame when the layout guard skipped a frame that already had rows.
  rexplorer's count is read with one `SendMessage`, but on 5,000 rows it can be read up to about 40 ms before the
  paint. The `Navigate2` COM calls and the `PrintWindow` renders compete with the shell for the CPU.
- The windows differ: Explorer opens at its saved size (large here), rexplorer at its default; Explorer also loads a
  navigation pane and a tab strip.
- Noise: this is one run of the script (7 measured opens per cell, the two programs taking turns), on a machine that
  ran other programs (the user's own desktop) throughout; the load was not measured. The run of 2026-10-10, which
  stopped Explorer's clock at its rows, gave 0.87-0.93 s for the folders up to 20,000 files, against 0.92-0.97 s for
  the first rows here. Read the ratios as "about 2x to 5x", not as exact figures.
- Small, flat folders of tiny files only: no network, no cloud placeholders, no thumbnails or icon-heavy folders, no
  sorting or grouping, one machine. Idle CPU was not measured.
- The `bench` example above times shell enumeration inside rexplorer alone and is not comparable to this table.

## License

MIT, see [LICENSE](LICENSE). RAR support bundles the UnRAR library, which has its own license: see
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). Security reports: [SECURITY.md](SECURITY.md). Contributing:
[CONTRIBUTING.md](CONTRIBUTING.md).
