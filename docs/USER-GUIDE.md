# rexplorer user guide

rexplorer is a file manager for Windows. It opens folders in tabs, with a sidebar, a preview pane and the same
right-click menu as Windows Explorer. This guide is for people who use it. The README has the build notes and the
developer details. Some features have not been checked by a person yet. The release notes list them under "Known
gaps": https://github.com/CodingDiego/rexplorer/releases

## Contents

- [Words used in this guide](#words-used-in-this-guide)
- [Install](#install)
- [Run a script](#run-a-script)
- [Make it the default, and what that changes](#make-it-the-default-and-what-that-changes)
- [Go back to Explorer](#go-back-to-explorer)
- [When rexplorer will not start](#when-rexplorer-will-not-start)
- [Keys](#keys)
- [Settings](#settings)
- [Updates](#updates)
- [Themes and icon themes](#themes-and-icon-themes)
- [Languages](#languages)
- [SFTP servers](#sftp-servers)
- [Command line](#command-line)
- [Troubleshooting](#troubleshooting)

## Words used in this guide

- **Win+R**: hold the Windows key and press R. The Run box opens. Type or paste a command and press Enter. The Run
  box understands names such as `%LOCALAPPDATA%` and `%APPDATA%`.
- **Command bar**: the row of buttons in the rexplorer window that starts with **New**, **Cut**, **Copy** and
  **Paste**.
- **More**: the button with three dots in the command bar. Its tooltip says "More". "More > Disk usage" means: click
  More, then click Disk usage in the menu that opens.
- **Gear**: the Settings button, at the right end of the bar with the address and the search box. Its tooltip says
  "Settings and updates". Alt+S opens its menu too. "Gear > Folder options..." means: click the gear, then click Folder
  options... in the menu that opens.
- **Install folder**: `%LOCALAPPDATA%\Programs\rexplorer`. Installing copies `rexplorer.exe` there.
- **Settings folder**: `%APPDATA%\rexplorer`. Your settings live there. Paste it into Win+R to open it.
- **Default file manager**: the program Windows starts when you open a folder or a drive, or press Win+E. Out of
  the box that is Windows Explorer. rexplorer can take that place, and give it back.

## Install

rexplorer changes only your own Windows account. It never asks for administrator rights and does not touch `HKLM`.
If you start the setup file or an install command as administrator anyway, on a PC with User Account Control on it
installs without those rights, for the account signed in to Windows; where it cannot do that it says so and changes
nothing. SECURITY.md lists what this does not cover.

### The short way: the setup window

Releases from 1.4.1 on have a setup file. Download `rexplorer-setup-<version>-x64.exe` (`-arm64` for ARM PCs) from
https://github.com/CodingDiego/rexplorer/releases and double-click it. The file is not signed, so Windows may show a
SmartScreen warning (see [Try it](#2-try-it)). Check the options you want and choose **Install**:

- **Make rexplorer the default file manager**: unchecked at first. See
  [Make it the default, and what that changes](#make-it-the-default-and-what-that-changes).
- **Copy my Windows Explorer settings**: see [below](#copy-your-windows-explorer-settings).
- **Look for new versions**: one request to GitHub a day.
- **Open rexplorer when setup finishes**.

To update, or to change these options later, run a setup file again. Clear the first box to give folders back to
Windows Explorer. **Cancel** changes nothing, unless an **Install** before it
failed partway: the steps that had finished stay. The steps below do the same by hand.

### 1. Get rexplorer

Download the zip from https://github.com/CodingDiego/rexplorer/releases. Most PCs need
`rexplorer-<version>-x64.zip`. `rexplorer-<version>-arm64.zip` is for ARM PCs. It has not been tested on ARM
hardware yet.

Right-click the zip and choose **Extract All**. The extracted folder holds `rexplorer.exe`, `install.ps1`,
`master-install.ps1` and `restore-explorer.ps1`. Keep this folder. Installing does not copy the scripts, and
`restore-explorer.ps1` is your way back to Explorer if rexplorer ever stops starting.

If you build rexplorer from source, `cargo build --release` writes `target\release\rexplorer.exe`. The scripts are
in the `scripts` folder of the source. The README has the build notes.

### 2. Try it

Double-click `rexplorer.exe`. A rexplorer window opens. Nothing is installed, and Windows Explorer still opens your
folders. rexplorer creates its settings folder on the first start.

The file is not signed, so Windows may show a SmartScreen warning the first time. Run it only if you trust where you
got it. To run it, click **More info**, then **Run anyway**.

### 3. Install it as a program

In rexplorer, choose **Gear > Install rexplorer...**. A question lists what will change. Choose **Yes**. Below it,
**Look for new versions** is unchecked: check it if rexplorer should ask GitHub once a day whether a newer version is
out (you can change this later with **Gear > Check for updates automatically**).

Install copies the program to `%LOCALAPPDATA%\Programs\rexplorer\rexplorer.exe`. It adds rexplorer to the Start menu
and to Settings > Apps, where you can uninstall it. It does **not** change which program opens folders. Windows
Explorer still does, and you start rexplorer yourself from the Start menu.

How to tell it worked: a message lists what was done. Its first line starts with "Copied to". rexplorer is now in the
Start menu.

If you choose **No**, nothing changes. If the install fails partway, a dialog offers two choices. **Roll back** undoes
every change this install made. **Keep changes** keeps them, and you can still undo them later with `--uninstall`.

You can also install with the script `install.ps1` from the extracted folder (see [Run a script](#run-a-script)). It
runs the same install, then asks whether to copy your Windows Explorer settings into rexplorer. Press Enter for
yes, or type `n` for no. Before the install it asks whether rexplorer should look for new versions: type `y` for yes;
Enter means no.

To update to a newer version, install the new `rexplorer.exe` the same way. Windows that are already open keep
working until you close them. rexplorer can also do it for you: see [Updates](#updates).

### Copy your Windows Explorer settings

rexplorer can read these Windows Explorer settings and use them: hidden files and protected operating system files,
file extensions, the status bar, preview handlers, check boxes, compact view, icons instead of thumbnails, the full
path in the title bar, pop-up descriptions, the start folder, recent files and frequent folders on Home, and
single-click to open.
Explorer's settings are only read, never changed. Run this in Win+R at any time:

```
%LOCALAPPDATA%\Programs\rexplorer\rexplorer.exe --import-explorer
```

A message lists what was copied, what was skipped and why. A value is copied only when you have not changed it in
rexplorer. To replace those values too, add `--overwrite`:

```
%LOCALAPPDATA%\Programs\rexplorer\rexplorer.exe --import-explorer --overwrite
```

Before it changes anything, it saves a copy of your settings as `settings.ini.bak-<date>` in the settings folder.

## Run a script

The scripts `install.ps1`, `master-install.ps1` and `restore-explorer.ps1` run in PowerShell, which comes with
Windows. To run one:

1. Open the folder that holds the script.
2. Hold Shift, right-click the script and choose **Copy as path**.
3. Press Win+R, type `powershell` and press Enter. A PowerShell window opens.
4. In that window, type `powershell -ExecutionPolicy Bypass -File ` (with a space at the end), then press Ctrl+V to
   paste the path. Press Enter.

The line then looks like this, with your own folder in it:

```
powershell -ExecutionPolicy Bypass -File "C:\Users\you\Downloads\rexplorer-1.5.0-x64\restore-explorer.ps1"
```

The script runs and prints what it did in the same window. Close the window when you are done. To add an option such
as `-RemoveProgram`, type it after the path, with a space before it.

## Make it the default, and what that changes

Making rexplorer the default file manager is a separate step. You can undo it at any time. **Install rexplorer
first** (see [Install](#install)): only the installed copy is ever made the default. Without an install, rexplorer
says it is not installed and changes nothing.

Choose one way:

- In rexplorer: **Gear > Make rexplorer the default file manager...**. A question lists the registry keys it will
  change. Choose **Yes**.
- In Win+R:

  ```
  %LOCALAPPDATA%\Programs\rexplorer\rexplorer.exe --register
  ```

- Install and make it the default in one go: run `master-install.ps1` (see [Run a script](#run-a-script)). Before it
  changes anything, it saves the keys it is about to change to
  `%LOCALAPPDATA%\rexplorer\backup\explorer-keys-<date>.reg`. At the end it prints where that file is and how to go
  back.

How to tell it worked: a message says "rexplorer now opens folders." Press Win+E. A rexplorer window opens.

If another program already took over one of these entry points, rexplorer changes nothing and names the key in its
message.

After that, these open in rexplorer:

- Opening a folder or drive from the desktop, a shortcut or another program.
- Win+E, the taskbar's File Explorer icon and Start's File Explorer. They open at your start folder, which is Home
  unless you changed it.
- Programs that run `explorer.exe` by its bare name, such as `explorer.exe /select,<file>`.
- Right-click on the desktop: rexplorer shows its own menu. This needs a small helper, `rexplorer --desktop`. It
  starts now and each time you sign in.

These stay Windows Explorer's: the desktop itself, the taskbar, Start, other programs' Open and Save dialogs,
Explorer windows that were already open, and programs that start `C:\Windows\explorer.exe` by its full path. A
program's "Show in folder" or "Open file location" that asks Windows to show a file opens its folder in rexplorer
with the file selected (several files at once end up selected together); a tab already at that folder is used when
it is the active one.

Everything install created is listed in `%LOCALAPPDATA%\Programs\rexplorer\install.txt`. What making it the default
changed is listed in `takeover.txt` in the same folder.

## Go back to Explorer

To keep rexplorer as a program but have folders open in Windows Explorer again, choose one way:

- In rexplorer: **Gear > Give folders back to Windows Explorer...**. This entry takes the place of "Make rexplorer
  the default file manager..." while rexplorer is the default. Choose **Yes**.
- In Win+R:

  ```
  %LOCALAPPDATA%\Programs\rexplorer\rexplorer.exe --unregister
  ```

How to tell it worked: a message says "Windows Explorer opens folders again." Press Win+E. A Windows Explorer window
opens. If rexplorer still opens, sign out and back in. Explorer windows that were already open, and the taskbar, can
keep the old setting until then.

To remove rexplorer completely, choose one way. Each gives folders back to Explorer first.

- In rexplorer: **Gear > Uninstall rexplorer...**. It asks first.
- Windows' Settings > Apps > rexplorer > Uninstall.
- `install.ps1` with the option `-Uninstall` (see [Run a script](#run-a-script)).
- In Win+R. It asks first; add `--quiet` to skip the question:

  ```
  %LOCALAPPDATA%\Programs\rexplorer\rexplorer.exe --uninstall
  ```

Giving folders back and uninstalling remove only the registry values that still name rexplorer. A value another
program changed since is left alone. Both also remove the desktop menu helper's Startup shortcut. Uninstall also
removes the Start menu shortcut, the Settings > Apps entry and the program copy. Your settings in `%APPDATA%\rexplorer`
stay, and an import from Explorer is not undone.

## When rexplorer will not start

Windows Explorer is still there, and you can put it back without rexplorer.

1. Press Win+R, type this and press Enter. A Windows Explorer window opens.

   ```
   C:\Windows\explorer.exe
   ```

2. In that window, go to the folder you extracted from the release zip. If you no longer have it, download the same
   zip again and extract it (see [Get rexplorer](#1-get-rexplorer)). You do not need to install it again.
3. Run `restore-explorer.ps1` from that folder (see [Run a script](#run-a-script)). In a source checkout it is
   `scripts\restore-explorer.ps1`.

How to tell it worked: the script prints "Windows Explorer opens folders, drives and Win+E again."

The script closes the rexplorer windows that run from the install folder. It removes every setting that makes
rexplorer open folders. It reads the install records when they are there, and otherwise uses its own list. It keeps
rexplorer installed as a program. It is safe to run more than once. Options, typed after the script's path:

- `-RemoveProgram` also removes the program. This happens anyway when `rexplorer.exe` is already missing.
- `-WhatIf` shows what the script would do and changes nothing.
- `-RestartShell` restarts `explorer.exe` at the end, so the running Explorer shell drops the old setting. It only
  does this when no Explorer window and no file copy is open. Close every Explorer window first, including the one
  from step 1. Without this option, sign out and back in instead.

After a master install you can also put the saved keys back exactly as they were. Press Win+R, type `cmd` and press
Enter. In the window that opens, type this line, with `<date>` replaced by the date in the backup file's name. To see
that name, paste `%LOCALAPPDATA%\rexplorer\backup` into Win+R.

```
reg import "%LOCALAPPDATA%\rexplorer\backup\explorer-keys-<date>.reg"
```

If rexplorer crashes, it restarts itself and restores your tabs. A tab that was still loading when it crashed
opens Home instead, so a folder that crashes rexplorer is not opened again. If it crashes again within 60 seconds,
it opens the folder in Windows Explorer instead. So a crash loop ends in Explorer.

## Keys

These are the defaults, taken from the key table in the app. Where you rebind a key, your setting wins.

### Move around

| Keys | Action |
|---|---|
| Enter, double-click | Open a folder, archive or file |
| Alt+Up | Up one folder |
| Alt+Left or Backspace, Alt+Right (mouse back and forward buttons) | Back, forward. Backspace goes Back as in Windows 11 Explorer. Up to 0.2.0 it went up one folder |
| F5, Ctrl+R | Refresh |
| Ctrl+L, Alt+D | Edit the address |
| F4 | Edit the address, with your recent places listed under it (newest first). Pick one to go there |
| Esc in the address | Close the suggestion list first. A second Esc leaves the address |
| Up, Down, Page Up, Page Down with suggestions shown | Move through the suggestions under the address or the search box. Enter takes the highlighted one, Tab puts it in the box and stays there |
| Right-click Back or Forward, or hold it about half a second | History menu |
| Alt or F10 alone | Move to the command bar (as in Windows 11 Explorer, there is no menu bar). Press again to come back |
| Ctrl+F, Ctrl+E, F3 | Search box (Enter searches, Esc stops) |
| Ctrl+P | Palette: recent places, bookmarks and subfolders, fuzzy matched |
| Ctrl+D | Pin the selected folders (or this folder) to Home |
| F6, Shift+F6 (also Tab, Shift+Tab) | Next, previous pane, the three toolbars included. They also leave a text preview |
| Left, Right, Home, End, then Enter, Space or Down (in a toolbar) | Move between buttons, then press one or open its menu (Down on Back or Forward opens the history). Esc returns to the files |
| Down past the last tiles on Home, then Left, Right, Space or Enter | Reach and pick the Recent, Favorites and Shared pills |
| Ctrl+Shift+E | Open this folder in Windows Explorer |
| Esc | Stop loading a folder, from the files, the sidebar, the breadcrumb, the tabs, the navigation buttons or either box (or press Stop, in Refresh's place while one loads); stop a search, or cancel a cut |

Long folder names in the address bar: each parent folder's name is cut at about 160 pixels (more at a larger
display scale or text size) and ends with "...". The current folder gets the rest of the space. It is cut only when
it cannot fit even alone. Hover a cut name to see it in full, or click the empty part of the bar to see the whole
path as text.

The sidebar's Favorites lists your bookmarks, then the folders pinned to Home (each marked with a pin), then the
folders you use most. Right-click a pinned folder to unpin it. Right-click a frequent one to pin it or to remove it
from the list. Every row has a menu on right-click (Shift+F10 or the Menu key too): Open, Open in new tab and Open in
new window, then the row's own entry, then the shell's menu for it (Properties, Eject, Map network drive...); hold
Shift for the extra verbs. Only folders are listed: a `.zip` you opened is a recent file, and Home shows those. A
bookmark to a share that does not answer, to a folder that is gone or to a file keeps its row with a plain folder icon
(the other rows show at once); it takes the real icon when it answers, and a drop on it does nothing until then.

When the folder a tab shows is deleted, renamed elsewhere or goes with its drive, the tab moves to the nearest folder
above it that still exists, or to This PC, and Back returns to the old place. This happens on the change itself, on F5,
when a drive is removed, and for a tab in the background when you show it. A folder you may not read, or on a share
that does not answer (asleep or slow), stays as it is.

### Tabs and windows

| Keys | Action |
|---|---|
| Ctrl+T, Ctrl+W | New tab, close tab |
| Ctrl+Tab, Ctrl+Shift+Tab | Next, previous tab |
| Ctrl+1 to Ctrl+8, Ctrl+9 | Tab number n, last tab |
| Ctrl+Enter, Ctrl+double-click, middle-click on a folder | Open in a background tab |
| Ctrl+N | New window |
| Drag a tab | Reorder it. Drop it on another rexplorer window to move it there, anywhere else to open it in a new window |
| All tabs (the chevron before +, shown when the tabs do not fit) | A menu of every tab, the current one checked: pick one to switch to it. The tab strip always keeps the current tab, its close button and + in view |
| F11 | Full screen |

### Files

| Keys | Action |
|---|---|
| F2, Delete, Shift+Delete, Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+A, Alt+Enter | The usual verbs on the selection (Alt+Enter is Properties) |
| F2, or click the name of a selected item again | Rename (the name is selected without its extension). Tab and Shift+Tab rename the next or previous item. With several items selected, every one gets the name you type followed by (1), (2)... in list order, each keeping its own extension (a folder has none); a name that is taken is skipped, and one Ctrl+Z undoes them all |
| Shift+F2, or More > Rename several... | With two or more items selected: build their new names from a pattern, see every old name beside its new one, then Rename. See [Rename several](#rename-several) |
| Ctrl+Shift+N | New folder, then rename it |
| Right-click the background, New | The shell's New submenu. A new text document or folder opens its rename. A new shortcut is only selected, because the shortcut wizard asks for its name |
| Ctrl+Shift+Enter | Run the selected program as administrator |
| Ctrl+Z, Ctrl+Y | Undo, redo: rename, new items, delete, paste (also "Keep both" copies) and drops. Undo only touches a file it can prove it made or moved. Otherwise it beeps. A file overwritten by Replace cannot be brought back |
| Ctrl+I | Invert the selection |
| Ctrl+Shift+C | Copy the selected paths as text |
| Ctrl+Shift+T, or right-click, More, Ctrl+P "Tags" | **Tags and note...** on the selection. See [Tags and notes](#tags-and-notes) |
| Right-click a file, More, or Ctrl+P "SHA-256" | **Copy SHA-256**: the selected files' SHA-256 digests on the clipboard; one file gives its 64 hex digits alone, several give one line each, `digest  name`, as `sha256sum` writes them. Folders are left out |
| Right-click one or more files, **Send via Bluetooth** | Pick a device paired with this PC and accept on it. A window shows the progress and can cancel it, and a message says how it ended. **Open Bluetooth settings** in the same window is where Windows pairs a device. Android phones and Windows PCs with "Receive files" open take files this way; an iPhone does not. A file of 4 GiB or more cannot be sent, and the first file that fails stops the rest: the message says how many were sent. You can go on using rexplorer meanwhile |
| Ctrl+` | Terminal in this folder |
| Right-click, Shift+F10, Menu key | The full shell context menu (Shift adds extended verbs) |
| Hold a drag near the top or bottom edge | The list, the Home page and the sidebar scroll: after a short wait one row at a time, twice as fast at the very edge. A list with a horizontal scroll bar does the same at its left and right edges |
| Drag over a folder | The folder that would take the drop is marked: a folder row of the list as if selected, a sidebar row, a breadcrumb or a Home tile as under the pointer |

### Rename several

Select two or more files or folders and press Shift+F2 (or More > Rename several..., the right-click menu, or the
palette, Ctrl+P). The dialog builds each new name in this order:

1. **New name**, a pattern. `{name}` is the old name without its extension, `{ext}` the extension, `{n}` a counter,
   `{date}` the item's modified date (`2026-12-21`), `{parent}` its folder's name. The counter starts at **Number
   from**, adds **Step** for each item in list order and has at least **Digits** digits (`{n}` with 3 digits gives
   `001`). The extension stays as it was unless the pattern uses `{ext}`.
2. **Find** and **Replace with**, on that name (not on the kept extension). Tick **Match case** to tell `a` from
   `A`. Tick **Regular expression** to find a pattern; the replacement can use its groups, `$1` or `${1}`. Without
   Match case, a regular expression ignores case only for the letters A to Z.
3. **Change case**: keep it, lowercase, UPPERCASE or Title Case.

The list shows every old name beside its new one as you type; a row whose name stays the same is grey and is not
renamed. A row that cannot be renamed says why: two items would get the same name, the folder already holds that
name, a character Windows does not allow, a reserved name such as CON or NUL, a dot or space at the end, no name, a
name or path that is too long, or a regular expression that does not work. With very many items and a heavy Find,
the list may say the names take too long to work out: simplify it or select fewer items. Rename stays off until every row is
fine. Names may be swapped or moved along (a to b and b to c). One Ctrl+Z puts every name back.

### Tags and notes

rexplorer can put **tags** (short labels such as `work` or `to print`) and a **note** (free text) on files and folders
of your disks and shares. Select one or more items and press Ctrl+Shift+T, or right-click and choose **Tags and
note...** (also in More and the palette). Type the tags separated by commas; the line under the field lists the tags
you already use. With one item selected the dialog also has its note, where Enter starts a new line; Save keeps both.
With several items selected the field starts with the tags they all have: a tag you add there goes on each of them, a
tag you take out comes off each, and their other tags and their notes stay as they are. **Remove tags and note** (the
right-click menu and More, when the selection has some) takes both off. Ctrl+Z undoes either.

A tag is 1 to 32 characters, without a comma or a line break, and the same in any case; an item has at most 16. A
note has at most 2,000 characters. Details shows them in two columns, **Tags (rexplorer)** and **Note** (the note's first line; Windows' own **Tags** column shows the tags kept inside a file),
off until you pick them in the column menu or Choose Details, in folders of your disks; like SHA-256 they cannot be
sorted or grouped by. Members of an archive and the drives in This PC cannot be tagged. `tag:` in the search box finds tagged items (see [Search](#search)).

Nothing is written into the files: rexplorer keeps it all in `tags.txt` in its settings folder (next to
`folders.txt`), for at most 20,000 items (past that, the ones changed longest ago go). Every rexplorer window reads
and writes the same file, so tags set in two windows are both kept. When rexplorer renames an item (F2, Rename
several, moves to the other pane, and the renames and moves Undo makes), its tags and note follow, also for everything inside a renamed
folder. An item renamed or moved within its drive by another program while its folder is open in a tab follows too
when Windows reports it as a rename, which it usually but not always does. A copy does not take the tags along. A deleted item keeps its entry, so Undo of the
delete brings the tags back. **An item renamed or moved while no rexplorer window shows its folder (by Explorer, a
script, another program), or moved to another drive outside rexplorer, loses its tags and note**: they stay under the old
name. A `tags.txt` written by a newer rexplorer is left alone, and tags and notes are read only until that version is
used again.

### Search

Type in the search box and press Enter. Words must all be in the name, in any case. Beyond that:

| Write | Finds |
|---|---|
| `*.pdf`, `repo*`, `??.txt` | `*` stands for any text and `?` for one character; with either, the pattern must fit the whole name (with its extension, shown or not) |
| `a OR b` | `OR` (capitals) joins the words around it: `invoice pdf OR docx` is `invoice` and (`pdf` or `docx`). `AND` (capitals) is the same as a space |
| `NOT word`, `-word` | Names without that word. Works on filters too: `-ext:pdf`, `NOT kind:picture` |
| `"two words"` | Quotes keep spaces in a word, and make `-` and `OR` ordinary text |
| `name:report*` | Only the name (`filename:`, `nombre:`) |
| `content:budget`, `content:"terms of"` | Files whose text holds it (`contents:`, `contenido:`) |
| `kind:`, `date:`, `size:`, `ext:` | Filters (`tipo:`, `fecha:`, `tamaño:` in Spanish) |
| `tag:work`, `tag:"two words"`, `tag:wo*`, `tag:` | Items that carry that tag (a whole tag, any case; `*` and `?` as above), or with `tag:` alone any tag (`etiqueta:`). See [Tags and notes](#tags-and-notes) |

In a folder the Windows Search index covers, plain words match file contents too (the index reads Office files, PDFs
and text), and `content:` always does. Outside the index, `content:` reads the files themselves: text files only
(UTF-8, UTF-16 or the system code page such as Windows-1252, up to 16 MB). Cloud placeholders that are not on this PC
are never opened, so searching does not download them. Office and PDF files outside the index are not searched by
content. To look in contents for plain words outside the index too, turn on **Always search file names and contents**
in Gear > Folder options... > Search; it can take several minutes.

A search is kept when you press Enter in the box, or open or select one of its results; one that only ran because you
paused while typing is not. The last 20 are offered in the drop-down under the box as you type, and Down in the empty
box opens the list, newest first. Enter on an entry (or a click) searches it at once; Tab puts it in the box and keeps
the keyboard there; Esc closes the list, and a second Esc leaves the box. A row the program selects for you (going
back to the tab, a refresh) does not keep the search. Nothing is kept while **Show recently used files** is off, and
the Clear button in Gear > Folder options... clears the searches with the recent folders, in every open window.

On one search result, or one recent or favorite file on the Home page, the right-click menu has **Open file location**
right after Open. It opens the folder that holds the item, in this tab, with the item selected; Back returns to the
results. Shortcuts keep the shell's own entry of that name, and it is not offered for several items.

On a folder (also a drive, a search result that is a folder, or a folder tile on Home) the right-click menu has **Open in new
tab** and **Open in new window** right after Open, as in the sidebar. With several folders selected only the tab entry is
offered, with one tab for each (at most 15). Files and archive members do not get them.

While search results show, the command bar keeps Sort and View and gains **Search options**: **Current folder only** or
**All subfolders** (the default) for this tab's search, then **Kind**, **Date modified** and **Size**, each with the values
the filters know. Picking a value writes the filter in the search box in place of an earlier one of the same kind and
searches at once; picking the checked one removes it. Current folder only adds no text to the box.

**Find duplicates** in More (or type "dup" in the Ctrl+P palette) on a folder of your disks lists the files below it that
have the same contents, in this tab; Back returns to the folder. Each set of identical files is a group, headed by the
file size and the number of copies, and the sets that waste the most space come first; inside a set the files are in
path order. Files are compared by size, then by the first 64 KB, then by the whole file (SHA-256), up to four at a
time in the background: the window stays usable and the status bar shows each step. Each set shows as soon as its files
are confirmed identical, the sizes with the fewest files first, and when the search ends the sets take their final
order. Esc stops it and keeps the sets confirmed so far; F5 runs it again. Files that are hard links to one another count once. Empty files, shortcuts and links, the inside of archives and
anything behind a junction or mount point are not compared, hidden and protected files follow the same rules as a
search, and cloud files that are not on this PC are skipped (the status bar says how many) and never downloaded. At most
5,000 files are listed, those confirmed first; the search then stops and the status bar says so. When the search is done the status bar shows the
number of sets and files and how much space deleting all but one copy of each would free. **Select all but one in each
set** in More selects every file but the first by path of each set; nothing is deleted until you press Delete, which
asks as usual and sends the files to the Recycle Bin. Before deleting, rexplorer checks the sizes and modification
times of every file in the selected sets, including the copies you keep. If anything changed, press F5 and review
the new results. Sorting by a column sorts the files inside each set.

A **Compress to** entry (ZIP file, 7z file, TAR file, Additional options) is added to the menu of files and folders on a drive
when Windows 11 provides it, however many are selected. In the Recycle Bin, **Restore all items** is in the background menu
and in More while the bin has something in it, and restores every item, those a filter hides too; it asks nothing. Items in
the Recycle Bin have no Open in new tab or Open in new window. A right-click on the address bar (Shift+F10 or the Menu key with it focused) offers **Copy
address** and **Edit address**.

Typing in the address bar and pressing Enter goes to a folder first. Then the name of a place opens it: This PC, Network,
Control Panel, Recycle Bin, Home, Libraries, Desktop, Documents, Downloads, Music, Pictures or Videos, in English or as
Windows names it in your language (a folder of that name in the current folder wins). Otherwise a program name (found as
Windows finds it: App Paths, then the PATH folders; the current folder only when PATH lists it) with optional arguments
starts in the current folder (your profile folder on Home or another place that is not a folder), a file path opens the
file, and `http:`, `https:`, `mailto:` and `ms-settings:` links open. A window run as administrator does not take programs
from your own App Paths, only the machine's. A relative name or path of a file that runs code (programs and scripts such as
.exe, .bat, .msi, .ps1 or .vbs, app packages such as .msix, disk images such as .iso or .vhdx, and every type Windows itself
calls dangerous) in the current folder is refused; type its full path to run it. So is a name Windows would read as
another file: one ending in a dot or a space, a stream such as `notes.txt:x`, or a short 8.3 name, judged as the file
Windows opens. A `.zip` or `.rar` path browses into it, and a program started while a `.zip` is shown starts in your
profile folder. Any other `scheme:` text (a link such as `search-ms:` or `ms-msdt:`) is never handed to its program:
it says "Cannot open ... This is not a folder", as anything else that is not a place does. Only what Windows itself
calls a folder opens in rexplorer, whether typed, given on the command line, saved in a tab, a bookmark or the recent
list, or dropped.

### Dual pane

Two file lists side by side, for copying or comparing between two folders. Each list shows one tab of the one tab
strip: the tab in the list you are not in has an outline in the strip.

| Keys | Action |
|---|---|
| F9, or View > Dual pane | Dual pane on or off. On, the other list shows the next tab, or a new tab on the same folder when there is only one. Off, the list you were in stays |
| F6, Shift+F6, or a click in a list | Move between the lists. The title, the address bar, the status bar and every command follow the list you are in |
| Shift+F5, or More > Copy to other pane | Copy the selection into the other list's folder |
| Shift+F7, or More > Move to other pane | Move the selection into the other list's folder |
| More > Swap panes | The two lists trade places; each keeps its folder, view, scroll and selection |
| Ctrl+Z | Undo the last copy or move, as one step |

Copy and move use Windows' own copy engine: it shows its progress for a long copy and asks Replace or Skip when a
name is taken. The other list must show a folder on a disk or a share; for anything else (Home, This PC, a search, a
zip folder) the copy is refused with a beep and the status bar says why. An SFTP folder in either list is refused
the same way: copy between it and the other list with Ctrl+C and Ctrl+V. With both lists on the same folder a copy
makes "- Copy" items, as a paste does, and a move is refused. One copy or move runs at a time; while it
runs, Ctrl+Z only beeps. With "Verify copies after Paste" on (Folder options > View), a copy is read back and
compared with its source as after a Paste; a move is not.

Everything else works on the list you are in: its columns and their widths (remembered for its folder), the SHA-256
column, Duplicates, Disk usage (shown in that list's place), Rename several, Tags and note, Paste and Esc to stop a
folder that is slow to open. The other list keeps what it shows; a file's tags and note show the same in both lists.

The divider between the lists can be dragged with the mouse. From the keyboard, Alt+F9 (View > Widen this pane)
gives the list you are in a tenth more of the width; F6 to the other list and Alt+F9 again widens that one. Each list
keeps at least 160 px, and the position comes back at the next start.

#### Compare and sync

| Keys | Action |
|---|---|
| Shift+F9, or View > Compare folders | Compare the two lists' folders, or end the compare shown |
| Ctrl+Shift+F9, or View > Differences only | Hide the rows that are the same in the other list, in both lists (again: show them) |
| View > Compare file contents | Files of the same size and time are read and compared byte for byte (slower; off by default) |
| Ctrl+F9, or View > Sync... | Show what a sync would do, and run it |
| Esc in a list | End the compare |

A compare reads both folders and their subfolders from the disk. Each list gets a Compare column, after Name, that
says for each row what it is against the other list: "Only here", "Newer here", "Older here", "Different" (the same
time but another size or other contents; for a folder, something inside it differs), "Same", or "Clash" (a file
against a folder, or two names that differ only in case). Rows that are not the same are tinted; a Windows contrast
theme shows the words only. The info tip of a row adds both sides' size and time, and the status bar counts the rows
of each kind. Times within 2 seconds count as the same (FAT and exFAT keep times to 2 seconds). While a compare
shows, both lists are in Details; they get their own view back when it ends. A reload of either folder (F5, or a
change on disk) compares again; showing another folder in either list, Swap panes or F9 off ends the compare. The
compare reads every file the disk has, hidden and system files too, even when the lists do not show them.

Sync shows a dialog. Choose the direction: from the first list's folder to the second's, the other way, or both ways
(each side gets what the other has newer or alone). The list below says, one row per item, what will be copied,
what will be replaced, and what is skipped and why; the line under it counts them. Run does it with Windows' copy
engine, which shows its own progress and asks Replace or Skip if a name appeared since the compare.

- A newer file replaces the older one; the older one goes to the Recycle Bin first, so undo brings it back. Where
  the Recycle Bin cannot take it (a network share, a removable drive, a path of 260 characters or more, a drive whose
  Recycle Bin is turned off or set smaller than the file) the dialog warns, Windows asks Replace or Skip, the newer
  file replaces the older one in place, and undo leaves that file alone: it cannot bring the older one back.
- A folder only on one side is copied whole.
- Nothing that is only on one side is ever deleted. A file that is "Different" (neither side is newer) and a "Clash"
  are skipped.
- One Ctrl+Z undoes the whole sync: the copies go to the Recycle Bin and the replaced files come back. A sync stopped
  in Windows' progress dialog undoes the part that ran.
- With "Verify copies after Paste" on, the copies of a sync are read back and compared with their sources.

Clicking a tab shows it in the list you are in; clicking the outlined tab moves you to the other list. A screen
reader reads each list as "First pane: folder" or "Second pane: folder", and the outlined tab with "(other pane)"
after its name. A window too narrow for two lists side by side puts the second under the first. In a right-to-left
language the first list is on the right. Dual pane comes back at the next start. When rexplorer reopens its tabs
(Folder options, or after a crash or an update), each list gets its tab back and the list you were in has the
focus; otherwise the second list shows the next tab, or a new tab on the same folder.

### View and panes

| Keys | Action |
|---|---|
| Ctrl+B | Show or hide the sidebar (More > Folder tree shows or hides the folder tree beside it) |
| Alt+S | The gear's menu: updates, Folder options, install, About. Esc closes it |
| Alt+P | Show or hide the preview pane |
| Alt+Shift+P | Show or hide the details pane |
| Ctrl+Shift+1 to 8 | Extra large icons, large icons, medium icons, small icons, list, details, tiles, content |
| Ctrl+wheel | Step through the views |
| Ctrl+numpad Plus | Fit every column to its content |

With one file selected, the details pane also shows what the file keeps about itself: **Title**, **Subject**, **Tags**,
**Authors**, **Comments** and **Rating**. Click a value (or F6 to the pane, then Enter or F2) to change it: Enter
writes it into the file, Esc or a click elsewhere leaves the file as it was. Separate tags and authors with `;`. For
the rating click a star or press 0 to 5; a click on the star it already has takes the rating off. Only values the
file's type can hold are offered (pictures, music and Office files, for example), and none for a read-only file, a file on a
network drive, one that is only in the cloud, or one inside an archive. A file another program has open shows its
values; if it cannot be written when you press Enter, a message says so and the file stays as it was.

Right-click the Details header for the column menu: **Size column to fit** (the column under the pointer),
**Size all columns to fit**, the folder's columns with check marks, and **More...**, which opens **Choose Details**
with every column the folder knows (Name cannot be unchecked); the View menu has the same dialog as **Choose
details...** while Details shows a folder. The columns you pick there stay, as many as you check, also when the folder
takes its columns from a folder type's default.

In a folder of your disks the column menu and Choose Details also offer **SHA-256**, off until you pick it: each
file's SHA-256 digest, read in the background for the rows on screen (never the whole folder at once). A cell shows
"…" while it is read, "Cannot be read" for a file that is locked or refused, "Online-only file" for a cloud file
that is not on this device (it is not downloaded for this), and nothing for a folder. A digest is kept while the
file's size and date stay the same and read again when they change. The column cannot be sorted, grouped or
filtered by (a click on its header beeps). Archives, search results, FTP and other places do not offer it.

Hover a column header to see a small chevron at its right edge, and click it to **filter** by one of the values in
that column (Type, say). A filtered column shows a filter glyph, the status bar reads "4 of 6 items", and the popup
has **Clear filter**. The Sort menu has the same list as "Filter by ...". Refresh keeps the filters; opening another
folder clears them. A filter also stays when you delete every item it shows: the list is empty ("0 of 4 items") until
you clear it. Filters work in folders, not in Home, search results or archives. A value longer than 60 characters is
shortened in the middle in the popup.

Groups show how many items they hold, and a chevron in each group header folds or unfolds it, as does a double click
anywhere on the header. Folded groups stay folded on refresh and when you switch tabs, not when you open another folder.
No row of a folded group is selected: folding a group takes its rows out of the selection and moves the focus to the
first row of the next open group, and a drag, Shift+click, Select all or Invert selection leaves them out. For the
keyboard, the **Sort** menu has
**Collapse all groups** and **Expand all groups** while the folder has groups. A right click on a group's header (not
only its chevron) opens a menu with **Collapse group** or **Expand group** and the same two entries.

The Thumbnails view is in the **View** menu of the command bar and has no default key.

The **View** menu ends with **Compact view** (rows 22 pixels high instead of 28, in the list and in the sidebar) and,
below it, **Item check boxes**, **File name extensions** and **Hidden items**; each has a tick while it is on, and a
pick changes the setting and saves it, as the same options in Folder options do. The status bar has two buttons at
its right end, **Details** and **Large icons**, the one for the view in force marked; they are not there on Home.
**More** starts with Undo, Select all, Select none, Invert selection and Properties. It holds the commands for files,
folders and the view; what is about rexplorer itself (updates, Folder options, the settings folder, installing, About)
is in the **gear**'s menu.

**Protected operating system files** are the items that are both hidden and system files (`pagefile.sys`, a drive's
`$RECYCLE.BIN`). "Show hidden files, folders and drives" does not show them: they stay out of the list until you
clear **Hide protected operating system files (Recommended)** in Folder options > View. A search and a breadcrumb's
drop-down follow the same rule (a search lists hidden files whatever the setting). The folder tree reads the two
switches when it is first shown, so a change shows there after you restart rexplorer.

A folder you have not set a view for opens in **Large icons** when it is your Pictures, Videos, Camera Roll or
Screenshots folder or lies inside one; every other folder opens as before. In Folder options > View, **Apply to
Folders** makes the open folder's view, sort, grouping and columns the default of every file system folder of its type
(a pictures folder, or any other) and forgets what the folders of that type remembered; it is off on Home, in a
search and inside an archive. **Reset Folders** forgets everything the folders remember and both defaults, and the
open folder shows its default view and columns at once. Both ask first and act at once. The defaults are kept in `folders.txt`
beside `session.txt` under the names `*general` and `*pictures`. Every rexplorer window, one opened with Ctrl+N too,
keeps what its folders remember in that one file, up to 500 folders (the least recently changed go first); a window
writes only the folders it changed, so what another window changed meanwhile stays.

With **Display the full path in the title bar** the window's title is the folder's full path for a file system
folder (other places keep their name). With **Show pop-up description for folder and desktop items**, resting the
pointer on an item shows its name when the list cuts it off, then its type, size and date modified, one per line.

**This PC** opens in Tiles, grouped as Explorer groups it: Devices and drives, Network locations (mapped drives and
network places), Folders, each title with its item count. Under every drive that answers, a bar shows how full it is
(red below 10 % free) and a line says how much is free of the total, so a drive that has no media or does not answer
has no bar. The folders Windows 11 hides in This PC (Documents, Music and the rest) are not listed; Home and the
sidebar have them. **Network** opens in Tiles too, grouped by category. It finds its devices while you look: the status
bar says "Searching for devices..." and the list grows as they answer, which can take up to half a minute; F5 searches
again. The view and grouping you choose for either folder are remembered.

**Disk usage** in More (or type "disk" in the Ctrl+P palette) on a folder of your disks shows, in this tab, what takes
the space below it: a map of nested rectangles, one per file and folder, each as large as its share of the bytes, with
what is inside the big folders drawn inside them two levels deep. Back returns to the folder and F5 reads it again; a
saved session reopens the folder itself, not the map. The sizes are read on a worker and the map fills in as they come
(the status bar counts items and bytes); Esc stops reading and keeps what was read. A label with the name and size sits
on every rectangle big enough for one, folders have a header band, and the files too small to draw are one hatched
"smaller items" rectangle. Resting the pointer on a rectangle shows its full path, its size and share of its folder, and
for a folder how many items it holds. A click on a folder, or Enter, zooms into it; Backspace, Alt+Up or Back go up one
level, and the breadcrumb shows where you are. Enter or a double-click on a file opens it as the file list does. The
arrow keys move between the rectangles of the level shown, Home and End go to the largest and the smallest, and typing a
name's first letters jumps to it. Right-click or Shift+F10 gives the item's shell menu with **Open in file list** (the
folder as a normal folder view, or a file's folder with the file selected); Delete and the menu's Delete send the item
to the Recycle Bin and take it off the map. **Details** (Ctrl+Shift+6, or the status bar's Details button) shows the
same level as a list sorted by size, with each item's size, share and item count; **Large icons** (Ctrl+Shift+2) brings
the map back. A screen reader reads each item as its name, size and share, then "Folder, n items" or "File", and its
position ("3 of 12").

What is counted: each file's size as Explorer shows it (not the space it takes on the disk), hidden and system files
included. A file with several hard links counts once per name, as knowing they are one would mean opening every file.
Cloud files that are not on this PC count as their full size and are never downloaded. Junctions, symbolic links and
mount points are never walked, so nothing is counted twice and nothing outside the folder is counted. Folders that
cannot be read are left out, and the status bar says how many.

### Change a key

Add a `[keys]` section to `settings.ini` in the settings folder, one line per command. Separate several chords with
commas:

```ini
[keys]
cmd.new_tab=Ctrl+K
cmd.terminal=Ctrl+Alt+T, Ctrl+`
```

Close every rexplorer window and start it again to use the new keys.

A line replaces all default keys of that command. For example, a line for `cmd.next_pane` also takes F6 and Tab away
from it. If you bind a chord that another command already uses, it is taken from that command. For example, `Ctrl+Y`
is Redo by default, so giving it to another command removes it from Redo.

Do not give a command a key that types or edits text, such as Space or Backspace without Ctrl or Alt. That key would
then also run the command while you type in the address bar.

Commands: `cmd.back`, `cmd.forward`, `cmd.up`, `cmd.refresh`, `cmd.address`, `cmd.address_history`,
`cmd.explorer`, `cmd.enter`,
`cmd.escape`, `cmd.properties`, `cmd.new_tab`, `cmd.close_tab`, `cmd.next_tab`, `cmd.prev_tab`, `cmd.palette`,
`cmd.terminal`, `cmd.toggle_sidebar`, `cmd.toggle_preview`, `cmd.toggle_details`, `cmd.search`, `cmd.pin`,
`cmd.view_details`, `cmd.view_icons`, `cmd.view_thumbnails`, `cmd.view_extra_large`, `cmd.view_medium`,
`cmd.view_small`, `cmd.view_list`, `cmd.view_tiles`, `cmd.view_content`, `cmd.new_folder`, `cmd.open_tab`,
`cmd.fullscreen`, `cmd.invert_selection`, `cmd.next_pane`, `cmd.prev_pane`, `cmd.new_window`, `cmd.undo`,
`cmd.redo`, `cmd.copy_path`, `cmd.fit_columns`, `cmd.paste_shortcut`, `cmd.run_as_admin`, `cmd.settings` (Alt+S), `cmd.rename_several`, `cmd.copy_sha256` (no key by default), `cmd.tags` (Ctrl+Shift+T), `cmd.remove_tags` (no key by default). `cmd.view_icons` is
Large icons. `cmd.paste_shortcut` has no default key.

A chord is any combination of `Ctrl`, `Alt` and `Shift` plus one key. The key can be a letter, digit or backquote
(these need Ctrl or Alt), `F1` to `F24`, `Left`, `Right`, `Up`, `Down`, `Enter`, `Esc`, `Tab`, `Space`,
`Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp` or `PageDown`. A line with no valid chord is ignored and the
command keeps its default keys. `Win` is not accepted.

## Settings

Most settings are in **Gear > Folder options...**, on the pages General, View and Search. Changes made there apply
at once.

Everything is also in `settings.ini` in the settings folder (`%APPDATA%\rexplorer`), a plain text file you can edit
with Notepad. **Gear > Settings folder** opens that folder in a new tab. Lines starting with `;` or `#` are comments.
A missing key takes its default. A value that cannot be read is ignored. Close every rexplorer window before you
edit the file. Your changes apply the next time rexplorer starts.

A profile is a named set of settings. You can keep several and pick one. `settings.ini` has one `[general]` section
and one `[profile <name>]` section per profile.

`[general]`:

| Key | Type | Default | Effect |
|---|---|---|---|
| `profile` | name | `default` | Which `[profile <name>]` is active. A name with no section uses the first profile. `--profile <name>` picks one for a single start. |
| `language` | `system`, `en`, `es`, `ar` or a code with a `lang\<code>.ini` | `system` | Language of rexplorer's own text. Applies at the next start. |

`[profile <name>]`:

| Key | Type | Default | Effect |
|---|---|---|---|
| `start` | path, `shell:` name or `::{CLSID}` | Home (`shell:::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}`) | Where a plain start and a new tab open. |
| `theme` | theme name, or `system` | `dark` | Theme file in `themes\` without `.ini`. `system` follows Windows' app mode (light or dark). |
| `view` | `details`, `small`, `medium`, `icons`, `thumbnails`, `extra-large`, `list`, `tiles` or `content` | `details` | View for a first run or `--profile`. Later runs use the saved session. |
| `show_tree` | true or false | `false` | Folder tree, right of the sidebar (alone when the sidebar is hidden). |
| `show_preview` | true or false | `false` | Preview pane. |
| `expand_to_folder` | true or false | not set | Whether the folder tree opens the way to the current folder. Not set: it follows Explorer's own "Expand to open folder" option. Gear > Folder options... > View > Navigation pane > Expand to open folder sets it. Off, the tree selects a folder only when it already shows it (otherwise nothing). On, the way is opened only to a folder on a fixed or RAM disk with no junction, symbolic link or mount point on the way, or to the desktop, This PC, Home, Quick access or the user's files. Network, removable and other virtual folders are never expanded automatically. |
| `tree_width` | number | `220` | Width of the sidebar and of the tree (each) in pixels at 96 DPI. Limited to 120 to 600. |
| `preview_width` | number | `360` | Preview pane width, same units and limits. |
| `show_hidden` | true or false | `false` | Show hidden files, folders and drives. |
| `show_extensions` | true or false | `true` | Show file extensions. |
| `single_click` | true or false | `false` | Open items with one click. Pointing selects. |
| `restore_tabs` | true or false | `false` | Reopen the last session's tabs at a plain start. |
| `win_e_window` | true or false | `false` | Win+E, the taskbar icon and Start's File Explorer open a new window when one is open already, as Explorer does. Off, they open a tab in it. A folder opened from another program is a tab either way. Folder options: "Open Win+E in a new window". |
| `search_delay_ms` | number | `250` | Wait after you stop typing before a search starts. The dialog accepts 50 to 5000. |
| `hover_preview_ms` | number | `2000` | Wait before a hover preview. Values are limited to 200 to 10000. |
| `underline_titles` | `hover` or `always` | `hover` | With single-click on, when item names are underlined. |
| `show_recent` | true or false | `true` | Recent files on Home. |
| `show_frequent` | true or false | `true` | Frequent folders on Home. |
| `show_cloud_files` | true or false | `true` | Cloud files on Home: files shared with you and recent files from your Microsoft account. Folder options: "Show files from Office.com". |
| `show_status` | true or false | `true` | Status bar. |
| `preview_handlers` | true or false | `true` | Use Windows preview handlers in the preview pane. |
| `item_checkboxes` | true or false | `false` | Check boxes for selecting items. |
| `show_protected` | true or false | `false` | Also show protected operating system files (hidden and system) when `show_hidden` is on. Folder options > View has it as "Hide protected operating system files", with the box on meaning `false`. |
| `compact_view` | true or false | `false` | Rows 22 px high instead of 28 at 96 DPI, in the list and the sidebar. |
| `never_thumbnails` | true or false | `false` | File icons in the icon views and tiles, never thumbnails. |
| `full_path_title` | true or false | `false` | The window's title shows the folder's full path (file system folders). |
| `item_tips` | true or false | `true` | Pop-up description (name, type, size, date modified) when the pointer rests on an item. |
| `search_system` | true or false | `true` | Searches of folders that are not indexed include system folders. |
| `search_archives` | true or false | `false` | Those searches also look inside ZIP, CAB and similar files. |
| `search_contents` | true or false | `false` | Outside the Windows Search index, plain words also match file contents (text files, read from disk: slow). `content:` does this whatever the setting. |
| `verify_copies` | true or false | `false` | Folder options > View, "Verify copies after Paste". A Paste (Ctrl+V, Paste on the command bar or the background's menu) that copies files into a folder of your disks is done by rexplorer itself, with Windows' own progress and conflict dialogs, and then every copy is read back and compared with its source by SHA-256. The status bar shows how far it is and Esc stops it. At the end a message says "N files verified", or names each copy that differs, could not be read, or was not made (skipped in the conflict dialog): those are never counted as verified. A copy to the other pane in dual pane (Shift+F5) is verified the same way. A Paste of cut files (a move) is not verified, because the source is gone once it has moved; nor are drag and drop and the Paste in the right-click menu of a folder. |
| `check_updates` | true or false | `false` | Opt-in: **Gear > Check for updates automatically**, Folder options > General, or the question of a new `--install` (unchecked). At startup, at most once a day, one HTTPS request to GitHub asks for the latest release. A newer one shows a notice. See [Updates](#updates). |
| `bookmark.<label>` | path | none | A bookmark: shown under Favorites, in the palette and in More > Quick access. |

`[keys]` is described in [Change a key](#change-a-key).

The app writes other files in the settings folder: `session.txt` (open tabs and pane state), `recent.txt` (palette
history), `home_hidden.txt` (the Home rows Delete hid), `window.txt` (window position), `folders.txt` (each folder's view, sort and columns), `update-check.txt`
(the last update check), and `last-folder.txt` and `crash-count.txt` (crash recovery). To reset that state, close
rexplorer and delete the file.

## Updates

rexplorer never looks for updates unless you ask it to.
rexplorer makes update requests only when you turn on the daily check or click Check for updates, only to GitHub, and sends nothing but its name and version.

**Look now: Gear > Check for updates...** A small window says what GitHub answered. You can go on working while it is
open; Esc closes it.

| It says | Meaning |
|---|---|
| rexplorer 1.5.0 is up to date. | Nothing to do. |
| rexplorer X is available. | **Download and install** asks once more, then installs it. **Later** closes the window. A copy you did not install, or a window running as administrator, offers **Open release page** instead |
| This copy is newer than the latest release. | You run a build that is not released yet |
| Could not reach GitHub. | No connection, or a proxy or firewall in the way. **Try again** asks again |
| GitHub is limiting requests from this network. | Many requests came from your network. The window says after what time to try again |
| GitHub's answer was not understood. | Something else answered (a hotel's sign-in page, say), or GitHub changed |

**Look every day: Gear > Check for updates automatically.** It is off by default. When enabled, rexplorer checks GitHub at
startup at most once a day and asks before downloading. It opens no window: a newer version shows as a notice at the
right end of the status bar and in the gear's menu. Click the notice, answer **Yes**, and restart rexplorer when it says
the new version is installed.

Before it installs anything, rexplorer checks that the download is complete and that it was built by rexplorer's own
release workflow. If that cannot be confirmed, nothing is installed and the window says **Installer verification
failed**. Do not install that file by hand. Try again another day; if it stays so, report it as `SECURITY.md` explains.

## Themes and icon themes

`theme=` in a profile names a file in `%APPDATA%\rexplorer\themes\`. `light.ini` and `dark.ini` are written on
first run. You can edit them or add your own. A name with no file uses the dark theme. Each file has one `[theme]`
section. Colors are `#RRGGBB`. Restart rexplorer to see your edits.

| Key | Type | Default (dark) | Effect |
|---|---|---|---|
| `dark` | true or false | `true` | Which built-in theme missing keys fall back to. |
| `mica` | true or false | `true` | Mica backdrop where Windows supports it. |
| `background` | color | `#202328` | Window frame, tabs, header, sidebar, status bar. |
| `surface` | color | `#282C32` | Cards and fields: the list, preview, path bar and search field. |
| `text` | color | `#F2F5FA` | Main text. |
| `secondary_text` | color | `#AEB9C8` | Column titles, details, status bar; the outline of fields and buttons in a theme of your own. |
| `accent` | color | `#67BCFF` | Accent color: keyboard focus, the selected row's mark, the active tab and view. |
| `selection` | color | `#233E57` | Selected items. |
| `border` | color | `#3B424C` | Kept for themes. Nothing draws border lines now. |
| `icon_theme` | folder name | none | A folder under `%APPDATA%\rexplorer\icons\`. Only a name: a path is ignored. |
| `font` | font name | `Segoe UI Variable Text` | Font. |
| `font_size` | number | `10` | Size in points. Limited to 6 to 72. |

The built-in light theme uses `#F1F3F6` for the background, `#FFFFFF` for the surface, `#192332` for the text,
`#596270` for the secondary text, `#005FB8` for the accent, `#D9EAFF` for the selection and `#D5DBE3` for the border.
A `light.ini` or `dark.ini` that an earlier version wrote and nobody edited gets these colors at the next start; a
file you edited, and any key you set, stays as it is.

An icon theme is a folder `%APPDATA%\rexplorer\icons\<name>\` with PNG files named by extension (`rs.png`,
`pdf.png`), plus `folder.png` and `file.png` for everything else. A folder with neither `folder.png` nor `file.png`
is ignored, and the Windows icons stay. rexplorer draws the theme's PNGs at small-icon size, for example in the
Details view. The folder `icons\default\` is written on first run with a `folder.png` and a `file.png`. With
`icon_theme=default`, rexplorer also exports Windows' own icons there in the background the first time. It never
overwrites a PNG, so you can replace any of them. The export writes `system-icons.txt` when it is done. Delete that
file to export again, for example after you install a program.

When Windows is in a contrast theme, rexplorer uses the system colors instead of the theme file. This was checked
by eye under one Windows 11 contrast theme.

Windows' **Settings > Accessibility > Text size** (up to 225%) grows rexplorer's text and the bars and rows that
hold it, live, without a restart: each bar is as tall as one line of its text plus its padding. The sidebar and the
side panes grow a little (up to a quarter), and give way before the file list does, so the list keeps room for its
names; on a short window the bars shrink to their text before the list loses its rows. Long text in a narrow place
ends in "...". Folder options and Connect pick up a new size the next time they open. This was checked by eye at
225% on Windows 11.

## Languages

rexplorer speaks English, Spanish and Arabic. With `language=system` it follows Windows. To choose, set
`language=en`, `language=es` or `language=ar` under `[general]` and restart rexplorer. Arabic lays the window out right
to left. The Arabic wording was reviewed by a second model (GPT Astra) on 2026-12-18 and corrected; no person who
reads Arabic has checked it yet.

To add or change a language, put a UTF-8 file `%APPDATA%\rexplorer\lang\<code>.ini` with `key=text` lines (under
1 MiB) in place and set `language=<code>`. The key names are in the English file of the source,
`crates/core/src/lang/en.ini`. Keys you leave out stay in English. A file with a `[meta]` section holding
`direction=rtl` lays the window out right to left.

## SFTP servers

Type `sftp://user@host/folder` in the address bar (Ctrl+L), with `:port` after the host when it is not 22. Leave
the folder out for your home folder on the server. Or press **Connect to server** on the toolbar and pick **SFTP**
as the protocol: the port becomes 22 and the password field is turned off, since rexplorer asks for the password
when it logs in. rexplorer uses the OpenSSH Client that comes with Windows; if it
is missing, rexplorer tells you how to add it (Settings > System > Optional features > Add an optional feature >
OpenSSH Client). Your `~\.ssh\config` (host aliases, ports, keys), your keys and the ssh agent work as in a terminal.

- **The first time** you connect to a server, rexplorer shows its key fingerprint (`SHA256:...`). Check it with
  the server's owner and press Yes to trust it; rexplorer remembers it in `%APPDATA%\rexplorer\known_hosts`. If a
  server's key changes later, rexplorer refuses to connect and names the file and line that hold the old key.
- **Passwords** are asked when connecting, in rexplorer's own window, and never saved. Do not put one in the
  address: such an address is refused. Each new connection asks again. A key with a passphrase is asked for its
  passphrase the same way, in a window that says it is a passphrase and names the key. If the connection drops,
  rexplorer says so; press F5 to connect again (the password is asked again).
- **What works**: Enter opens a folder or a file (a temporary copy opens; changes to it stay on your PC, and the copy is removed when rexplorer closes), the
  preview pane shows pictures and text, column headers sort, Ctrl+C copies files out, Ctrl+V uploads files and
  folders, F2 renames, Delete removes for good after asking (a server has no Recycle Bin), Ctrl+Shift+N makes a
  new folder. Transfers show a progress window with Cancel. Right-click, Shift+F10 or the Menu key opens a menu
  of these: Open, Copy, Rename and Delete on files; Paste and New folder on the folder; Copy address and Refresh.
- **User names** in an address may hold letters (any language), digits, `.`, `_`, `-` (not first), `@` and `\`
  (`me@corp.example`, `CORP\me`; not last). For a name with a blank or another sign, leave the user out of the
  address and set `User` for that host in `~\.ssh\config`.
- **Replacing a file**: a pasted file goes up as `.<name>.part-<number>` and takes its name once whole. When it
  replaces a file, the old one is set aside as `.<name>.old-<number>` until the new one has its name, then removed;
  if the server refuses a rename, the old file is put back. If even that is refused, or the connection ends while the
  files are being renamed, rexplorer deletes nothing and tells you the names to look for. A transfer cut short (the PC turned off) can leave a `.part-` file on the server: delete it there.
- **A different kind of key**: if rexplorer knows one kind of key for a server and the server now offers another,
  it warns that this may be an attack; do not connect unless the server's owner confirms the new key.
- **Closing the window** during a transfer stops it; rexplorer and its ssh.exe end within a few seconds. What went
  wrong after the window closed (a replace cut short, with the names to look for) is written to rexplorer's log,
  `%APPDATA%\rexplorer\rexplorer.log`.
- **What does not**: Cut, drag and drop, thumbnails, Properties or search on a server; in dual pane, Copy and Move
  to other pane (Shift+F5, Shift+F7: use Ctrl+C in one list and Ctrl+V in the other). The SHA-256, Tags and Note
  columns, Tags and note, Rename several, Duplicates and Disk usage are for folders on your disks only.
  Names Windows cannot use (`CON`, a trailing dot, a line break) are not shown; the status bar counts them.

## Command line

Run these in Win+R with the full path of the installed copy, for example:

```
%LOCALAPPDATA%\Programs\rexplorer\rexplorer.exe --help
```

`--help` shows this list in a window:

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
  --quiet             with --install, --uninstall, --register or --unregister: no dialogs, a failure rolls back; the exit code is the result (0 done, 1 failed)
  --check-updates     with --install: look for new versions once a day (answers its question with yes)
  --no-check-updates  with --install: do not look for new versions (answers its question with no)
  --import-explorer   copy Windows Explorer's settings into the active profile (backs up settings.ini)
  --overwrite         with --import-explorer: also replace values you changed in rexplorer
  --recover           restore the previous session after a crash
  --desktop           run the helper that shows rexplorer's context menu on the desktop
  --desktop-icons     show the desktop's icons in a rexplorer window (opt-in, primary monitor)
  --new-window        open a separate window (does not hand off; saves no session)
  --restart           reopen the saved tabs (Windows starts rexplorer so after a restart for an update)
  --elevated          when started elevated, stay so (drive-wide indexed search) instead of restarting unelevated
  -h, --help          show this help
```

`--install`, `--uninstall`, `--register` and `--unregister` ask first. These four exit with 0 when done, 1 when failed and 2 when you answer No. With `--quiet` nothing is asked, so the result is the
exit code alone. `--import-explorer` exits with 0 when done and 1 when it could not write the settings.

Folders can be paths, `shell:` names, `::{CLSID}` strings, UNC paths or .rar paths. A file path opens its folder with
the file selected. Explorer-style arguments work too: `/select,<path>`, `/e,<path>`, `/root,<path>`, `/n` and
`/separate`. A second launch passes its folders to the window that is already running and exits. An unknown option
that starts with `-` shows an error and this list; an unknown `/` switch is skipped. An `http:`, `https:`, `mailto:` or
`ms-settings:` link (such as `ms-settings:display`) or an app (`shell:AppsFolder\<app>`) opens when it is the only
argument. Beside other arguments it is refused with "Cannot open", as any other `scheme:` text always is: rexplorer
never starts the program registered for such a link.

## Troubleshooting

**I want Explorer back right now.** See [Go back to Explorer](#go-back-to-explorer). If rexplorer does not start,
see [When rexplorer will not start](#when-rexplorer-will-not-start): Win+R, `C:\Windows\explorer.exe`, then run
`restore-explorer.ps1`.

**A folder seems to hang.** While a folder loads, its name shows in the tab and the title bar, and the status bar
says "Loading…". After about 120 ms the list shows placeholder rows that pulse. The window is not frozen. Big
folders, network drives and slow shell extensions can take a while. Wait, or press Back, or open another folder. F5
tries again. If one path always hangs (for example a disconnected network share), open it in Windows Explorer with
Ctrl+Shift+E.

**A drive locked by BitLocker.** When you open it yourself, Windows' unlock prompt comes up. Once the drive is unlocked
its files are listed. If you close the prompt, the status bar says the drive is locked; unlock it later and press F5.

**"Access denied" or a share that wants a password.** When you open a folder yourself (a click, Enter, the address
bar, the sidebar or the tree) and Windows refuses it, rexplorer asks Windows once more with its window, so Windows
can ask you: "You don't currently have permission to access this folder" with Continue (which changes the folder's
permissions for good, through the administrator prompt, as in Explorer), or its sign-in box for a share. Cancel
leaves the "Access denied" message. A mapped drive letter that is not connected is not asked about yet: open it in
Explorer with Ctrl+Shift+E. Nothing asks for a tab reopened at start, a refresh, or a folder opened in a new
or background tab.

**After a restart for an update.** When Windows is set to restart apps after signing in, it starts rexplorer again
with the tabs it had (`--restart`), whatever "Reopen the last tabs at startup" says. A crash or a hang never does that:
rexplorer's own recovery handles those.

**The whole window stops responding.** Windows adds "(Not Responding)" to the title and the window ignores clicks.
After 5 seconds rexplorer writes a line about it to `%APPDATA%\rexplorer\rexplorer.log`. rexplorer does not end
itself. Wait a little. If it does not come back, end rexplorer in Task Manager (Ctrl+Shift+Esc), then start it again.
To reach the folder at once, use Windows Explorer: Win+R, `C:\Windows\explorer.exe`. Add the lines from
`rexplorer.log` to a GitHub issue.

**Double-clicking a folder does nothing.** Try Enter. A folder opened from another program goes to the rexplorer
window that is already open. When that window is busy, the new launch waits for it, up to about 13 seconds, and then
opens a window of its own. If no window appears at all, try Ctrl+Shift+E to open the folder in Explorer. If this
keeps happening, give folders back to Explorer (see [Go back to Explorer](#go-back-to-explorer)).

**Dragging files to some program does not work.** Drags into Explorer, Edge, VS Code, WhatsApp and other programs were
proven ([#75](https://github.com/CodingDiego/rexplorer/issues/75)); other programs were not tried. A drag that did
nothing leaves a line in `%APPDATA%\rexplorer\rexplorer.log`. Add it to the issue. Copy and paste (Ctrl+C, Ctrl+V)
works.

**F2 or click-again rename does not work.** Both were proven with a real keyboard and mouse (see
[EXPLORER-PARITY.md](EXPLORER-PARITY.md)). If it fails for you, open an issue and say where. Right-click, Rename is
the fallback. Inside a .rar, rename is not possible (archives are read-only) and F2 says so.

**Undo beeps and does nothing.** Undo only touches a file it can prove it made or moved. If the file was changed,
replaced or re-created since, it is left alone on purpose.

**Search is slow or misses files.** Searches of non-indexed folders walk the disk. Turn off
**Include system folders**, **Include compressed files (ZIP, CAB...)** or **Always search file names and contents** in
Gear > Folder options... > Search. A
search of a whole drive started from rexplorer with `--elevated` uses the drive's index instead.

**rexplorer starts unelevated even though I ran it as administrator.** On purpose: Explorer never shows an
elevated folder window. To stay elevated, open Command Prompt with **Run as administrator** and run:

```
"%LOCALAPPDATA%\Programs\rexplorer\rexplorer.exe" --elevated
```

**My settings are broken.** Close rexplorer and edit or delete `%APPDATA%\rexplorer\settings.ini`. A fresh one is
written with defaults at the next start. Unreadable values are ignored anyway. Backups made by `--import-explorer`
are the `settings.ini.bak-<date>` files in the same folder. A `settings.ini` that cannot be read as settings at all (not
text, or none of its `[general]`, `[keys]` or `[profile ...]` sections) starts rexplorer with the defaults and a message
saying so, once; the file is left as it was, with a copy as `settings.ini.bad` that no save touches.

**It crashed.** It restarts itself and restores your tabs (`--recover`), except a tab that was still loading, which
opens Home. The second crash within 60 seconds opens
the folder in Windows Explorer instead. After a crash, rexplorer offers to open the crash reports folder. Two things
are kept on your disk, and nothing is uploaded:

- `%APPDATA%\rexplorer\rexplorer.log` records hangs of the window, panics, failed drags and how each update ended. It starts again once it
  passes 64 KB.
- `%LOCALAPPDATA%\rexplorer\crashes` holds a crash dump (`.dmp`) for each crash and a short `.txt` report beside
  it. For a panic the report holds the message and stack, written at once. For any other crash it holds the
  exception, the address and the module, written when rexplorer next starts (usually right away, by the automatic
  restart). The newest 10 dumps are kept, each with its report. One empty `.seh` file in that folder while
  rexplorer runs is normal. If `%LOCALAPPDATA%` is not set, the temp folder is used instead.

To report a crash, attach what you are comfortable sharing from these files to a GitHub issue, or send a private
report as `SECURITY.md` explains. Read the `.txt` first. The `.dmp` can hold names of files you had open. Say what
you did before the crash and which version you ran. **Gear > About rexplorer** shows the version.
