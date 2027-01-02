# Changelog

Every release, newest first. `.github/release-notes.md` holds the text of the release being prepared; at release
time its content is added here under the new version, including its Known gaps. Every user-visible change adds
a line under Unreleased. Sections up to 0.1.4 were rebuilt from git history and predate the Known gaps rule.

## Unreleased

- Ctrl+Z pressed in the instant a delete ends now says that a delete is still running; before, it
  could beep or undo the action before the delete.
- Editing a file's title, tags or rating in the details pane keeps the file selected; now and then it was
  deselected.
- Window, tab and settings changes are saved even when a backup or virus scanner holds the file for up to
  half a second.
- A share window that fails to open leaves its reason in `rexplorer.log`.

## 1.6.1 - 2026-12-31

- Drag from the blank space beside a file name to select files in Details, List, and Small icons. Hold the
  pointer past the edge to keep selecting as the list scrolls.
- Drag to select tiles and recent files on Home. Ctrl toggles the items the box crosses, Shift adds to
  the selection, and holding the pointer past the edge scrolls the page.
- To move files, drag from a file name, an icon, or an already selected file.

**Known gaps.** Hosted Windows mouse tests cover Details, List, edge scrolling, and moving files by dragging.
Home was tested with simulated input. Small icons and Ctrl or Shift drag in the file list have no real-mouse
coverage. Right-button box selection is unavailable. See the
[Explorer parity checklist](https://github.com/CodingDiego/rexplorer/blob/master/docs/EXPLORER-PARITY.md)
and the 1.6.0 entry for other known gaps.

## 1.6.0 - 2026-12-28

Changes since 1.5.0.

- The desktop icons view (`--desktop-icons`): a file made just as it starts now shows, its icon list has a name for
  screen readers, and Rename always opens the name for editing.
- The details pane (Alt+Shift+P) edits what a file keeps about itself: title, subject, tags, authors, comments and
  rating. Click a value, or press Enter or F2 on it; Enter writes it into the file, Esc leaves the file as it was.
- Screen readers and other assistive tools can now act on the tabs, sidebar, address bar, Home, toolbars, status bar
  and command palette directly: select a tab, open a place, open a button's menu.
- Opening a drive locked by BitLocker brings up Windows' unlock prompt and the status bar says the drive is locked. It
  showed an empty folder before, while Explorer opened error windows.
- Making rexplorer the default no longer claims programs that start `explorer.exe` by name; that never worked. The key
  older versions wrote is removed when folders are given back.
- The column headings in Rename several and Sync folders are readable in the dark theme.

**Known gaps.** The full checklist is `docs/EXPLORER-PARITY.md`: 179 behaviours, 159 proven on the exe (WORKS) and 3
more on a scratch install base, 5 built but not proven (UNVERIFIED), 12 PARTIAL.
- Editing properties was proven on .jpg files only. Office and audio files, the right-to-left layout and a real screen
  reader were not tried, and Windows' own .mp3 handler dropped an edit of Comments without an error on a small test
  file. Dates, folders, several selected files, network drives and files only in the cloud stay read-only.
- A drive locked by BitLocker was tried on hosted runners with a fixed drive: the prompt came up, and the drive
  listed once unlocked. Going to the drive again while its prompt is open leaves that tab saying "locked" after the
  unlock, until F5. BitLocker To Go was not tried.
- Send via Bluetooth was never tried with a real device: the menu entry, the device list and the protocol against
  a test receiver were run, the radio path was not. A file of 4 GiB or more is refused, and iPhones do not accept
  files this way.
- Install commands started from an administrator's terminal: the hand-over to the signed-in account is covered by
  unit tests only and was never run from an elevated prompt. `SECURITY.md` lists the cases it does not cover.
- Gallery without Windows Search is ordered by date modified, not by the date a photo was taken, leaves videos
  out and shows new pictures on F5. It was not tried on a PC where the search index runs, where nothing changes.
- Ctrl+Z after a cancelled folder copy leaves the partial folder (undo never deletes what it cannot prove it made).
- Undo does not restore a file overwritten by Replace, does not undo a merged folder, and gives no undo for New,
  rename or shortcuts on a share that reports no file ids.
- A drag out to another program once went undelivered (1 of 4 tries), and a torn-out Home tab once landed in the
  other rexplorer window instead of a new one (1 of 2); neither was reproduced. A drag that does nothing leaves a
  line in `rexplorer.log`.
- With rexplorer as the file manager, folders and Win+E were proven on a hosted Windows Server 2025 and folders on
  Windows 11 on arm64; on Windows 11 build 26300, Win+E was proven on a test profile only, not on a registered install.
- Delete on Home, now that it can hide a row, was not run on a local file nor on a mix of cloud and local files.
- `ftp://` is for browsing: copying to or from an FTP folder in rexplorer's window was not proven.
- The desktop icons view (`--desktop-icons`, opt-in): rename, delete, undo, its menu and kept icon places were run by
  window messages on a test folder. A drag with a real mouse, drops from other programs, paste, most of its menu's
  commands, a second monitor, and delete and rename on the real desktop were not. New > Folder in its menu does not open
  the new name for editing. It looks up every icon in one go: about 1 s at its start and 0.2 s after each change for
  the 36 items of the one desktop measured.
- Run as administrator and Empty Recycle Bin were never invoked in testing.
- Update now was tested end to end without the network, never against a real release. The release job checks this
  release's files with the app's own verifier before it publishes; no installed copy has yet updated itself
  through the attestation check.
- Still not fully proven from 1.1.0: the reopen after a restart for an update was not run through a real update;
  Continue in the "You don't currently have permission" question and a share's sign-in box need a person; Restore all
  items was not run on a real Recycle Bin; the sidebar's touch panning was not run on a touch screen.
- The setup window was not tried with a screen reader, nor with "Run as administrator" under another account. Install
  rexplorer in the Settings menu still shows the older question instead of it.
- The desktop's menu is built ahead, so an entry of a program installed since shows from the second right-click on.
- Display scale and Text size: 200 % and 250 %, drags between monitors of different scales and Text size 225 %
  applied by Windows' Settings were shown on hosted runners with a virtual 4K display (#121), not seen by a person
  on a physical display. At Text size 225 % the wider sidebar takes width from the list, and the arrow of the "Open
  rexplorer to" box in Folder options stays small. Fixed or user-set widths do not grow with the text.
- Screen readers: NVDA was heard only through its speech log on a hosted runner; nobody has listened, and Narrator
  was never run. NVDA now reads rexplorer's own controls through UI Automation, so some wording changed: the command
  bar's menu buttons read "button, collapsed" where they read "menu button, collapsed, submenu", and address crumbs add
  "collapsed". The suggestion list and Disk usage still answer the older interface only. The preview pane's caption is
  not spoken on its own: selecting a file reads the same name, type and size in the list.
- Arabic: no person who reads Arabic has checked it; its layout was seen only on screenshots from a hosted runner.
- Not yet tried by a person: Windows 10 (22H2 was never run; Windows Server 2022 stands in for it, #114), OneDrive
  placeholders, an MTP phone, removable media and a Samba share (#117).
  Install, register and uninstall on a clean machine ran on hosted VMs only. An upgrade was run over a real
  1.0.0-rc.2 install, not from one published release to the next and not while rexplorer was the default file
  manager. ARM64 hardware ran only the smoke test's hosted checks, on a GitHub runner.
- The exe is not code-signed, so SmartScreen may warn (#59). The winget package is submitted and not published
  (#63): Microsoft's validation of 1.5.0 passed on 2026-12-27 and it waits for a moderator.
  On a hosted runner SmartScreen also stopped a `winget install` of the unsigned exe with "Windows protected your
  PC", and an unattended install waits for that answer.

## 1.5.0 - 2026-12-27

Changes since 1.4.1.

- Send via Bluetooth in a file's right-click menu, on the desktop too, sends the selected files straight to a paired
  phone or computer: pick the device, accept on it, and a window shows the progress with a Cancel button. Not yet
  tried with a real device: only the menu entry, the device list and the protocol against a test receiver were run.
- Delete no longer takes the window over: its confirmation and progress are windows of their own, as in Explorer, so
  you can go on using, minimize or restore rexplorer while files are deleted or the question waits. The same goes for
  Shift+Delete, Home, Disk usage and the desktop's icons.
- Share in a file's right-click menu, on the desktop too, opens the Windows share sheet, as the command bar's Share
  does. It did nothing before.
- A program that adds the same command to the right-click menu in both the old and the Windows 11 way, as Acrobat does
  with "Convert to Adobe PDF", is listed once.
- Selected files, folders and tabs are one clean shape in every view, the sidebar, Home and the bars: the selection
  fills it and a single ring marks where the keyboard is, without a separate bar or an outline cut by the icon. In a
  window that is not in front the selection is paler and has no ring. Only one row at a time shows as pointed at.
- In the icon views a long name's second line and its ring are no longer cut at the bottom of the window, and a folder
  of files with very long names no longer slows the window down.
- Pressing Back or Forward and letting go away from the button no longer navigates.
- Menus are easier to read: the current entry is filled, with a clear ring when you move with the keys, instead of a
  thin outline; icons, names and shortcuts line up, and rows have more room. A submenu another program fills, and a
  dark menu taller than the screen, still look as Windows draws them, as do all menus in a contrast theme.
- Menus and submenus no longer flicker, or flash light in the dark theme, for a moment as they open.
- A file's right-click menu starts with Open and its group, as in Explorer; Copy SHA-256 and Tags and note come right
  after.
- A Settings button (the gear at the right end of the top bar, Alt+S) holds what is about rexplorer itself: updates,
  Folder options, the settings folder, Make rexplorer the default file manager, Install or Uninstall, and About. These
  moved there from More, which keeps the commands for files, folders and the view.
- Check for updates... in that menu asks GitHub on the spot and says what it answered: up to date, a newer version, no
  connection, or GitHub limiting requests and until when. A newer version can be installed from the same window. The
  daily check stays off until you turn it on, now also with Check for updates automatically in the menu, and rexplorer
  makes no update request otherwise.
- When Update now fails, the notice opens a window that says why instead of the release page. After a failed
  verification it offers no way to install that file.
- Update now installs a release only when it can also prove where the exe was built: releases now carry
  `rexplorer-<version>.sigstore.json`, the build's Sigstore attestation, and the app checks with it that this
  repository's release workflow built exactly the downloaded exe at that version's tag. A release without it, or
  one that does not verify, installs nothing; the SHA-256 list alone no longer does. Replaced release files and an
  older release offered as a newer one are refused. SECURITY.md says what it proves and what it does not.
- Update now never installs a version that is not newer than both the running and the installed copy, and the
  downloaded installer checks that again itself. Its downloads follow one redirect, to GitHub's own hosts only.
- `rexplorer.exe` loads Windows' DLLs from System32 only: a DLL planted next to a downloaded setup exe is not loaded.
- Started from an administrator's terminal on a PC with User Account Control on, `--install`, `--uninstall`,
  `--register`, `--unregister`, `--import-explorer` and the setup window now run without those rights, for the
  account signed in to Windows, and still return their exit code; where they cannot, they change nothing and exit
  with 1. A PC with User Account Control off installs as before, and SECURITY.md lists what this does not cover. A
  window kept elevated opens the release page in a browser with the desktop's rights. Not yet run from an
  administrator's terminal: the hand-over itself is covered by unit tests only.
- A settings, theme or session save no longer gets lost when another program (a scanner, a backup, a script) has the
  file open at that moment: the save is tried again for a tenth of a second. A session save that still fails is
  written to `rexplorer.log`.
- An install or update that is interrupted no longer leaves the install folder without `rexplorer.exe`, and two
  installs started at once wait for each other.
- A release is published only from a tag on `master`, and only after the app's own verifier has accepted its exes.
- With the Windows Search service off, Gallery lists the pictures of your Pictures library, newest first (the newest
  5,000 at most). It was empty. rexplorer asks whether the service runs and does not start it.

**Known gaps.** The full checklist is `docs/EXPLORER-PARITY.md`: 178 behaviours, 158 proven on the exe (WORKS) and 3
more on a scratch install base, 6 built but not proven (UNVERIFIED), 11 PARTIAL.
- Send via Bluetooth was never tried with a real device: the menu entry, the device list and the protocol against
  a test receiver were run, the radio path was not. A file of 4 GiB or more is refused, and iPhones do not accept
  files this way.
- Install commands started from an administrator's terminal: the hand-over to the signed-in account is covered by
  unit tests only and was never run from an elevated prompt. `SECURITY.md` lists the cases it does not cover.
- Gallery without Windows Search is ordered by date modified, not by the date a photo was taken, leaves videos
  out and shows new pictures on F5. It was not tried on a PC where the search index runs, where nothing changes.
- Ctrl+Z after a cancelled folder copy leaves the partial folder (undo never deletes what it cannot prove it made).
- Undo does not restore a file overwritten by Replace, does not undo a merged folder, and gives no undo for New,
  rename or shortcuts on a share that reports no file ids.
- A drag out to another program once went undelivered (1 of 4 tries), and a torn-out Home tab once landed in the
  other rexplorer window instead of a new one (1 of 2); neither was reproduced. A drag that does nothing leaves a
  line in `rexplorer.log`.
- With rexplorer as the file manager, Win+E through the desktop helper was proven on a test profile, not yet on a
  registered install.
- Delete on Home, now that it can hide a row, was not run on a local file nor on a mix of cloud and local files.
- `ftp://` is for browsing: copying to or from an FTP folder in rexplorer's window was not proven.
- The desktop icons view (`--desktop-icons`, opt-in) shows the desktop and follows it; of its menu only Send to >
  Compressed (zipped) folder was run, on a hosted runner, and its rename, delete and drops were never run. It looks
  up every icon in one go: about 1 s at its start and 0.2 s after each change for the 36 items of the one desktop
  measured. Run as
  administrator and Empty Recycle Bin were never invoked in testing.
- Update now was tested end to end without the network, never against a real release. The release job checks this
  release's files with the app's own verifier before it publishes; no installed copy has yet updated itself
  through the new check.
- Still not fully proven from 1.1.0: the reopen after a restart for an update was not run through a real update;
  Continue in the "You don't currently have permission" question and a share's sign-in box need a person; Restore all
  items was not run on a real Recycle Bin; the sidebar's touch panning was not run on a touch screen.
- The setup window was not tried with a screen reader, nor with "Run as administrator" under another account. Install
  rexplorer in the Settings menu still shows the older question instead of it.
- The desktop's menu is built ahead, so an entry of a program installed since shows from the second right-click on.
- Display scale and Text size: 200 % and 250 %, drags between monitors of different scales and Text size 225 %
  applied by Windows' Settings were shown on hosted runners with a virtual 4K display (#121), not seen by a person
  on a physical display. At Text size 225 % the wider sidebar takes width from the list, and the arrow of the "Open
  rexplorer to" box in Folder options stays small. Fixed or user-set widths do not grow with the text.
- Screen readers: NVDA was heard only through its speech log on a hosted runner; nobody has listened, and Narrator
  was never run. In that log the first row of the file list is queued twice, 5 ms apart, each time the focus enters
  the list. The preview pane's caption is not spoken on its own: selecting a file reads the same name, type and size
  in the list. A screen reader that does not
  bring its own IAccessible2 support into rexplorer's process gets no position from it.
- Arabic: no person who reads Arabic has checked it; its layout was seen only on screenshots from a hosted runner.
- Not yet tried by a person: Windows 10 (22H2 was never run; Windows Server 2022 stands in for it, #114), OneDrive
  placeholders, an MTP phone, a BitLocker-locked drive, removable media, `\\wsl$` and a Samba share (#117).
  Install, register and uninstall on a clean machine ran on hosted VMs only. An upgrade was run over a real
  1.0.0-rc.2 install, not from one published release to the next and not while rexplorer was the default file
  manager. ARM64 hardware ran only the smoke test's hosted checks, on a GitHub runner.
- The exe is not code-signed, so SmartScreen may warn (#59). The winget package is submitted and not published
  (#63): Microsoft's validation of 1.3.0 passed on 2026-12-22 and it waits for a moderator.
  On a hosted runner SmartScreen also stopped a `winget install` of the unsigned exe with "Windows protected your
  PC", and an unattended install waits for that answer.

## 1.4.1 - 2026-12-22

Changes since 1.3.0. 1.4.0 was tagged but never published: a check of the release job failed on a machine without
Docker. The program is the same.

- Menus and submenus no longer open blank white until the pointer passes over them: Windows sometimes left a menu
  unpainted after its fade-in. The desktop menu's first icons are drawn for the dark theme too.
- The desktop's right-click menu opens at once: other programs' entries are collected before the click, at sign-in and
  after each menu. An entry of a program installed since shows from the second right-click on.
- A setup window: `rexplorer-setup-<version>-x64.exe` (or `-arm64`), a new release file, opens it with a double-click,
  and `rexplorer --setup` from any copy. Check boxes choose whether to make rexplorer the default file manager, copy
  Windows Explorer's settings, look for new versions and open rexplorer at the end. Over an installed copy it shows
  what is set and changes it.
- Folder options keeps its tabs and actions in view while the page scrolls. Connect adapts to translated labels.
  Long filenames in Details keep the extension visible when space allows.
- Duplicate searches read growing files to the end. Delete checks each affected set again for changed size or
  modification time, including the copy you keep. Stopped searches flag incomplete sets.
- Undo of a sync or a copy to the other pane leaves skipped files and merged folders alone.
- Sync no longer deletes an older file before copying the newer one where the Recycle Bin cannot take it (a
  network or removable drive, a very long path, a drive whose Recycle Bin is off or smaller than the file): the
  newer file replaces it in place, so a copy that fails or is stopped leaves the older file. Names that differ only by letters Windows keeps apart (the Kelvin sign and K) are
  no longer treated as one file by Compare.
- Rename several stays responsive whatever is typed: New name and Replace take 255 characters, a new name stops
  growing once it is too long, a regular expression too large to match quickly is refused, and a preview that would
  take longer than two seconds stops and says so instead of holding the window.
- Files fetched from an SFTP server to open, preview or copy go to a folder made for that run, for your account
  only, and are removed when rexplorer closes.
- Tags follow moves to the opposite pane and survive an editor replacing a file while its folder is watched.
- SFTP uploads preserve earlier recovery files. Copy reports skipped links and conflicting Windows filenames.

- A new look, measured from the text: the bars, rows and headings are as tall as their text needs at any text size
  and display scale, so 225% text no longer squeezes the file list. The sidebar and side panes give way before the
  list does, Home's tiles keep their size, and a short window keeps its selected row in view.
- Keyboard focus is always visible: a two-pixel outline inside the focused tab, button, breadcrumb, row or tile, and
  around the search box and the address bar while you type in them. A selected row also has a short accent mark at
  its start, so selection and focus no longer look alike.
- New built-in colors, with stronger text and outlined fields and buttons: Connect, Rename several, Tags and the
  dialogs' buttons show where to type and which button is the default. A `light.ini` or `dark.ini` nobody edited gets
  the new colors; your own theme keeps every color it sets. Contrast themes keep the system colors.
- Many tabs no longer push the current tab, its close button or + out of sight: tabs shrink to a minimum width, and
  an All tabs button lists the rest.
- The search box keeps its "Search" prompt until you type, also while the window is narrow. Search results show the
  end of each folder path ("C:\...\Project\Atlas") instead of cutting it off.
- Column headings are semibold, line up with the names under them and show the sort arrow after the title. The
  current folder in the breadcrumb is bold, the active tab is bold with an accent line, and the palette shows its
  search field and fits each result's folder.
- Menus use Windows' own check marks again, at the size Windows draws them.
- The app icon has hand-placed 20 and 24 pixel versions, so the title bar and taskbar stay sharp at 125% and 150%.
- A new app icon: a ribbon folded into an R, blue with a teal face, in place of the crab. It is still rexplorer's
  own drawing, made by `scripts/make-icon.py`, in the same eight sizes.
- Tags and a note on files and folders: Ctrl+Shift+T (or Tags and note... in the right-click menu, More and the
  palette) sets comma-separated tags on the selection, and a note on one item; Remove tags and note takes them off,
  and Ctrl+Z undoes both. Details can show them in two columns, Tags (rexplorer) and Note, off by default, and `tag:work` (or
  `tag:` for any tag) in the search box finds tagged items. Nothing is written into the files: rexplorer keeps them in
  `tags.txt` in its settings folder, shared by every window, and they follow an item rexplorer renames (F2, Rename
  several, Undo), and usually one renamed by another program in a folder a tab shows.
- Details has a SHA-256 column, off by default (the column menu or Choose Details, in folders of your disks): each
  file's digest, read in the background for the rows on screen and kept while the file's size and date stay the same.
  Copy SHA-256 (right-click a file, More, or the palette) puts the selected files' digests on the clipboard.
- Folder options > View has "Verify copies after Paste", off by default: rexplorer does the Paste of copied files
  itself and then reads every copy back, comparing it with its source; a message names any copy that differs, could
  not be read or was skipped. Moves are not verified.
- What a folder remembers (view, sort, grouping, columns, their order and widths) is kept by every window: a window
  opened with Ctrl+N now remembers its folders too, and a window writes only the folders it changed, so two windows
  no longer undo each other. A column resized just before a tab switch stays with its own folder. Reset Folders shows
  the open folder in its default view and columns at once. A folder opened in another view and then switched to Details shows
  the column widths and order it remembers.
- Extract all to... opens its folder dialog on the archive's own folder, not on the profile folder.
- Large icons, the other icon views and Tiles show the cloud mark Details shows: a white check on a green disc on a
  file kept "always on this device" (white over any picture, in any theme), a blue cloud on an online-only one.
- Folder options > View has "Expand to open folder" (under Navigation pane): the folder tree opens the way to the
  current folder. Left as is, it follows Explorer's own option, as before; Restore defaults makes it follow it again.
- A folder that is slow to open, such as a share that does not answer, can be given up: Esc (from the list, the
  sidebar or the folder tree, the breadcrumb, the tabs, the navigation buttons, the search box or the address bar),
  or Stop, which
  stands in Refresh's place while a folder loads, leaves the tab on the folder it was on, and no error box or
  sign-in comes when Windows gives up later, nor from a tab closed meanwhile. A Back or Forward given up, one or
  several, keeps the whole history. A second into the wait the status bar names the place and says Esc stops it,
  and a screen reader reads that line; a new window's or tab's first load, which has no folder to go back to, is
  named without offering Esc.
- The preview pane shows the text files and pictures of an FTP folder, as it shows local ones. The file is read
  through Windows' own FTP folder on a worker, up to 32 MB, as for archive members (a file larger than that, even
  one that grew since it was listed, is not shown). The copy is made for this run under a name of rexplorer's own,
  in a folder only you can open, and nothing can write over it while it is shown; F5 copies it again, and a copy
  given up (the selection moved, the pane closed) is never shown or kept. Windows' FTP folder answers a listing from
  its own cache for some seconds, in Explorer too, so an F5 pressed right after a file changed on the server can
  still show the old text; a later F5 shows the new one.
- The suggestion lists under the address bar and the search box are rexplorer's own instead of Windows': they
  follow the theme (dark rows in the dark theme, system colors in a contrast theme), grow with the Windows text size,
  line up right to left, and list past searches newest first. Tab puts the highlighted suggestion in the box without
  leaving it; a screen reader hears "Suggestions" and each row's position. The address bar offers what it did:
  the names in the typed folder, the browsing history (local places under their paths), the addresses typed in
  Explorer and the Run list, read without holding up typing. A suggestion taken opens what it showed, exactly (a
  folder named with `%` is not read as a variable), only while the box and its text are as they were, and the
  pointer over a row never makes Enter take it. Nothing holding a password is offered, read out or kept as a past
  search, and past searches kept with one are dropped.
- Rename several (Shift+F2, More, the palette, or the right-click menu of two or more items): new names from a
  pattern with `{name}`, `{ext}`, a counter `{n}` (start, step, digits), `{date}` and `{parent}`, then find and
  replace (plain or a regular expression with `$1` groups, match case or not) and a change of case. Every old name
  shows beside its new one before anything changes; names that would clash, exist already, hold a character Windows
  refuses, are reserved (CON, NUL...), end in a dot or space or grow too long are shown on their row and stop OK. The
  renames, swaps and chains included, are one Ctrl+Z.
- More > Find duplicates (also in the Ctrl+P palette) lists the files below the current folder that have the same
  contents, in sets, the set that wastes the most space first, in the current tab (Back returns to the folder). Each set
  shows as soon as it is confirmed, while the search goes on. Files are compared by size, then by the SHA-256 of their
  first 64 KB, then of the whole file, up to four at a time; hard links count once; empty
  files, links, junctions and cloud files that are not on this PC are left out, so nothing is downloaded. The status
  bar shows the progress, then how many sets and files there are and how much space deleting the extra copies frees.
  More > Select all but one in each set keeps the first by path of each set; nothing is deleted until you press Delete.
- More > Disk usage (also in the Ctrl+P palette) shows what takes the space below a folder as a treemap you can zoom
  into, filled in as the sizes are read on a worker, with Esc to stop. Every item is reachable by keyboard (arrows,
  Home, End, type-ahead, Enter, Backspace) and read by screen readers with its size, share and position; Details shows
  the same level as a list sorted by size. The item's shell menu (Open, Delete, Properties) and "Open in file list" work
  on the map.
- Dual pane (F9, or View > Dual pane): a second file list beside the first, each showing one tab of the one tab
  strip. The other pane's tab is outlined in the strip and a screen reader hears "(other pane)" after its name; each
  list is read as "First pane: folder" or "Second pane: folder". F6 moves between the lists, and the window's title,
  address bar and commands follow the list that has the focus. Shift+F5 copies and Shift+F7 moves the selection into
  the other pane's folder through Windows' own copy engine (its progress, Replace or Skip, and errors); one Ctrl+Z
  undoes it. With "Verify copies after Paste" on, a Shift+F5 copy is verified as a Paste is. Columns, the SHA-256
  column, Duplicates, Disk usage, Rename several and Tags and note each work on the list you use them in. More > Swap panes trades their places. A window too narrow for two lists side by side stacks them;
  right to left, the first pane is on the right. Dual pane comes back at the next start; when the tabs are reopened,
  each pane gets its tab back and the focus is where it was.
- SFTP: type `sftp://user@host:port/folder` in the address bar to browse a server's folders in a tab, sort them,
  open and preview files (through a temporary copy, never uploaded back), copy out, paste in, rename, delete and make
  new folders. It uses the OpenSSH Client that ships with Windows (an optional feature; rexplorer says how to add it
  when it is missing), so your `~\.ssh\config`, keys and agent work as they do in a terminal. A new server's key is
  shown with its SHA-256 fingerprint and asked about; a changed key is refused. Passwords are asked each time and
  never kept, and an address with a password in it is refused. Names Windows cannot use are left out and counted in
  the status bar. Connect to server offers FTP or SFTP (the port follows the choice; SFTP has no password field),
  and an SFTP folder has its own right-click menu with what it supports. Pasting over a file on a server never
  loses both copies: the old one is replaced in one step where the server allows it, else put back when the new one
  cannot take its name. Closing the window during a transfer ends it, and ssh.exe with it, within seconds. In dual
  pane an SFTP folder can be shown in either list; Shift+F5 and Shift+F7 say they do not work with one (Ctrl+C and
  Ctrl+V do), and a Paste, rename or delete is shown in the list it was made in even if you moved to the other.
- Paste (Ctrl+V in a folder or on the desktop) no longer does nothing when another program holds the clipboard for a
  moment: it reads it again for a third of a second, then says the clipboard is busy.
- Compare folders in dual pane (Shift+F9, or View > Compare folders): both lists get a Compare column saying, for
  each row against the other pane, "Only here", "Newer here", "Older here", "Different", "Same" or "Clash", a tint
  per state (none in a contrast theme, where the words carry it), a line in the info tip with both sides' size and
  time, and a count in the status bar. Subfolders are compared too and a folder that differs somewhere below is
  "Different". Differences only (Ctrl+Shift+F9) hides the same rows in both lists; Compare file contents reads files
  of equal size and time and compares their bytes. A reload of either folder compares again; Esc or another folder
  in either pane ends it. Both lists are in Details while a compare shows and get their own view back after.
- Sync (Ctrl+F9, or View > Sync...): a dialog shows, for first to second, second to first or both ways, what will be
  copied, what will be replaced and what is skipped and why; Run does it with Windows' copy engine. A file replaced
  goes to the Recycle Bin first, so one Ctrl+Z undoes the whole sync, a stopped one included. Nothing that is only on
  one side is deleted, and a file against a folder or two names that differ only in case are never synced.
- The divider between the two lists can be dragged, and Alt+F9 widens the list you are in by a tenth (F6, then
  Alt+F9, widens the other); each list keeps at least 160 px, and the position comes back at the next start.

**Known gaps.** The full checklist is `docs/EXPLORER-PARITY.md`: 177 behaviours, 158 proven on the exe (WORKS) and 3
more on a scratch install base, 6 built but not proven (UNVERIFIED), 10 PARTIAL.
- Ctrl+Z after a cancelled folder copy leaves the partial folder (undo never deletes what it cannot prove it made).
- Undo does not restore a file overwritten by Replace, does not undo a merged folder, and gives no undo for New,
  rename or shortcuts on a share that reports no file ids.
- A drag out to another program once went undelivered (1 of 4 tries), and a torn-out Home tab once landed in the
  other rexplorer window instead of a new one (1 of 2); neither was reproduced. A drag that does nothing leaves a
  line in `rexplorer.log`.
- With rexplorer as the file manager, Win+E through the desktop helper was proven on a test profile, not yet on a
  registered install.
- Delete on Home, now that it can hide a row, was not run on a local file nor on a mix of cloud and local files.
- `ftp://` is for browsing: copying to or from an FTP folder in rexplorer's window was not proven.
- The desktop icons view (`--desktop-icons`, opt-in) shows the desktop and follows it; of its menu only Send to >
  Compressed (zipped) folder was run, on a hosted runner, and its rename, delete and drops were never run. It looks
  up every icon in one go: about 1 s at its start and 0.2 s after each change for the 36 items of the one desktop
  measured. Run as
  administrator and Empty Recycle Bin were never invoked in testing.
- Update now was tested end to end without the network, never against a real release; 1.2.1 is the first release
  it can install.
- Still not fully proven from 1.1.0: the reopen after a restart for an update was not run through a real update;
  Continue in the "You don't currently have permission" question and a share's sign-in box need a person; Restore all
  items was not run on a real Recycle Bin; the sidebar's touch panning was not run on a touch screen.
- The setup window was not tried with a screen reader, nor with "Run as administrator" under another account. More >
  Install rexplorer still shows the older question instead of it.
- The desktop's menu is built ahead, so an entry of a program installed since shows from the second right-click on.
- Display scale and Text size: 200 % and 250 %, drags between monitors of different scales and Text size 225 %
  applied by Windows' Settings were shown on hosted runners with a virtual 4K display (#121), not seen by a person
  on a physical display. At Text size 225 % the wider sidebar takes width from the list, and the arrow of the "Open
  rexplorer to" box in Folder options stays small. Fixed or user-set widths do not grow with the text.
- Screen readers: NVDA was heard only through its speech log on a hosted runner; nobody has listened, and Narrator
  was never run. In that log the first row of the file list is queued twice, 5 ms apart, each time the focus enters
  the list. The preview pane's caption is not spoken on its own: selecting a file reads the same name, type and size
  in the list. A screen reader that does not
  bring its own IAccessible2 support into rexplorer's process gets no position from it.
- Arabic: no person who reads Arabic has checked it; its layout was seen only on screenshots from a hosted runner.
- Not yet tried by a person: Windows 10 (22H2 was never run; Windows Server 2022 stands in for it, #114), OneDrive
  placeholders, an MTP phone, a BitLocker-locked drive, removable media, `\\wsl$` and a Samba share (#117).
  Install, register and uninstall on a clean machine ran on hosted VMs only. An upgrade was run over a real
  1.0.0-rc.2 install, not from one published release to the next and not while rexplorer was the default file
  manager. ARM64 hardware ran only the smoke test's hosted checks, on a GitHub runner.
- The exe is not code-signed, so SmartScreen may warn (#59). The winget package is submitted and not published
  (#63): Microsoft's validation of 1.3.0 passed on 2026-12-22 and it waits for a moderator.
  On a hosted runner SmartScreen also stopped a `winget install` of the unsigned exe with "Windows protected your
  PC", and an unattended install waits for that answer.

## 1.3.0 - 2026-12-21

Changes since 1.2.1.

- "Show files from Office.com" (Folder options, and Home's right-click menu; `show_cloud_files`, on by default). Off, Home
  hides the cloud files of your Microsoft account, including files other people shared with you. Importing Explorer's
  settings takes over Explorer's own choice.
- Delete on a Home row the shell cannot delete, such as a file shared with you, takes the row off Home; it only
  beeped before. Ctrl+Z brings it back, and Clear in Folder options brings back every hidden row. The file itself is
  not touched.
- rexplorer starts on a Windows without the Visual C++ Redistributable. Every earlier release needed it and showed
  "MSVCP140.dll was not found" instead of starting. The runtime is now inside the exe.

**Known gaps.** The full checklist is `docs/EXPLORER-PARITY.md`: 168 behaviours, 148 proven on the exe (WORKS) and 3
more on a scratch install base, 6 built but not proven (UNVERIFIED), 11 PARTIAL.
- Ctrl+Z after a cancelled folder copy leaves the partial folder (undo never deletes what it cannot prove it made).
- Undo does not restore a file overwritten by Replace, does not undo a merged folder, and gives no undo for New,
  rename or shortcuts on a share that reports no file ids.
- A drag out to another program once went undelivered (1 of 4 tries), and a torn-out Home tab once landed in the
  other rexplorer window instead of a new one (1 of 2); neither was reproduced. A drag that does nothing leaves a
  line in `rexplorer.log`.
- With rexplorer as the file manager, Win+E through the desktop helper was proven on a test profile, not yet on a
  registered install.
- Delete on Home, now that it can hide a row, was not run on a local file nor on a mix of cloud and local files.
- `ftp://` is for browsing: copying to or from an FTP folder in rexplorer's window was not proven.
- The desktop icons view (`--desktop-icons`, opt-in) shows the desktop and follows it; of its menu only Send to >
  Compressed (zipped) folder was run, on a hosted runner, and its rename, delete and drops were never run. It looks
  up every icon in one go: about 1 s at its start and 0.2 s after each change for the 36 items of the one desktop
  measured. Run as
  administrator and Empty Recycle Bin were never invoked in testing.
- Update now was tested end to end without the network, never against a real release; 1.2.1 is the first release
  it can install.
- Still not fully proven from 1.1.0: the reopen after a restart for an update was not run through a real update;
  Continue in the "You don't currently have permission" question and a share's sign-in box need a person; Restore all
  items was not run on a real Recycle Bin; the sidebar's touch panning was not run on a touch screen.
- The address bar's and the search box's drop-down stays light in a dark theme, its rows overlap at a 225 % text
  size, and it is not mirrored right to left (1.0.0 and 1.1.0 are the same).
- Display scale and Text size: 200 % and 250 %, drags between monitors of different scales and Text size 225 %
  applied by Windows' Settings were shown on hosted runners with a virtual 4K display (#121), not seen by a person
  on a physical display. At Text size 225 % the wider sidebar takes width from the list, and the arrow of the "Open
  rexplorer to" box in Folder options stays small. Fixed or user-set widths do not grow with the text.
- Screen readers: NVDA was heard only through its speech log on a hosted runner; nobody has listened, and Narrator
  was never run. In that log the first row of the file list is queued twice, 5 ms apart, each time the focus enters
  the list. The preview pane's caption is not spoken on its own: selecting a file reads the same name, type and size
  in the list. A screen reader that does not
  bring its own IAccessible2 support into rexplorer's process gets no position from it.
- Arabic: no person who reads Arabic has checked it; its layout was seen only on screenshots from a hosted runner.
- Not yet tried by a person: Windows 10 (22H2 was never run; Windows Server 2022 stands in for it, #114), OneDrive
  placeholders, an MTP phone, a BitLocker-locked drive, removable media, `\\wsl$` and a Samba share (#117).
  Install, register and uninstall on a clean machine ran on hosted VMs only. An upgrade was run over a real
  1.0.0-rc.2 install, not from one published release to the next and not while rexplorer was the default file
  manager. ARM64 hardware ran only the smoke test's hosted checks, on a GitHub runner.
- The exe is not code-signed, so SmartScreen may warn (#59). The winget package is submitted and not published
  (#63): Microsoft's validation of 1.2.0 stopped on the missing Visual C++ runtime, fixed here.
  On a hosted runner SmartScreen also stopped a `winget install` of the unsigned exe with "Windows protected your
  PC", and an unattended install waits for that answer.

## 1.2.1 - 2026-12-19

Changes since 1.2.0.

- A command bar menu (New, Sort, View, Search options, More) opened with Enter, Space or Down, or by a screen reader,
  opens with its first entry selected, as in Explorer, so the screen reader names it. Down on Back or Forward does
  the same for their history menu. Opened with the mouse, a menu still has nothing selected.
- Alt+P and Alt+Shift+P tell a screen reader which pane is now shown or hidden ("Preview pane shown", "Details pane
  hidden"), wherever the focus is.

**Known gaps.** The full checklist is `docs/EXPLORER-PARITY.md`: 168 behaviours, 148 proven on the exe (WORKS) and 3
more on a scratch install base, 6 built but not proven (UNVERIFIED), 11 PARTIAL.
- Ctrl+Z after a cancelled folder copy leaves the partial folder (undo never deletes what it cannot prove it made).
- Undo does not restore a file overwritten by Replace, does not undo a merged folder, and gives no undo for New,
  rename or shortcuts on a share that reports no file ids.
- A drag out to another program once went undelivered (1 of 4 tries), and a torn-out Home tab once landed in the
  other rexplorer window instead of a new one (1 of 2); neither was reproduced. A drag that does nothing leaves a
  line in `rexplorer.log`.
- With rexplorer as the file manager, Win+E through the desktop helper was proven on a test profile, not yet on a
  registered install.
- `ftp://` is for browsing: copying to or from an FTP folder in rexplorer's window was not proven.
- The desktop icons view (`--desktop-icons`, opt-in) shows the desktop and follows it; of its menu only Send to >
  Compressed (zipped) folder was run, on a hosted runner, and its rename, delete and drops were never run. It looks
  up every icon in one go: about 1 s at its start and 0.2 s after each change for the 36 items of the one desktop
  measured. Run as
  administrator and Empty Recycle Bin were never invoked in testing.
- Update now was tested end to end without the network, never against a real release; 1.2.1 is the first release
  it can install.
- Still not fully proven from 1.1.0: the reopen after a restart for an update was not run through a real update;
  Continue in the "You don't currently have permission" question and a share's sign-in box need a person; Restore all
  items was not run on a real Recycle Bin; the sidebar's touch panning was not run on a touch screen.
- The address bar's and the search box's drop-down stays light in a dark theme, its rows overlap at a 225 % text
  size, and it is not mirrored right to left (1.0.0 and 1.1.0 are the same).
- Display scale and Text size: 200 % and 250 %, drags between monitors of different scales and Text size 225 %
  applied by Windows' Settings were shown on hosted runners with a virtual 4K display (#121), not seen by a person
  on a physical display. At Text size 225 % the wider sidebar takes width from the list, and the arrow of the "Open
  rexplorer to" box in Folder options stays small. Fixed or user-set widths do not grow with the text.
- Screen readers: NVDA was heard only through its speech log on a hosted runner; nobody has listened, and Narrator
  was never run. In that log the first row of the file list is queued twice, 5 ms apart, each time the focus enters
  the list. The preview pane's caption is not spoken on its own: selecting a file reads the same name, type and size
  in the list. A screen reader that does not
  bring its own IAccessible2 support into rexplorer's process gets no position from it.
- Arabic: no person who reads Arabic has checked it; its layout was seen only on screenshots from a hosted runner.
- Not yet tried by a person: Windows 10 (22H2 was never run; Windows Server 2022 stands in for it, #114), OneDrive
  placeholders, an MTP phone, a BitLocker-locked drive, removable media, `\\wsl$` and a Samba share (#117).
  Install, register and uninstall on a clean machine ran on hosted VMs only. An upgrade was run over a real
  1.0.0-rc.2 install, not from one published release to the next and not while rexplorer was the default file
  manager. ARM64 hardware ran only the smoke test's hosted checks, on a GitHub runner.
- The exe is not code-signed, so SmartScreen may warn (#59). The winget package is submitted and not published
  (#63); on a hosted runner SmartScreen stopped a `winget install` of the unsigned exe with "Windows protected your
  PC", and an unattended install waits for that answer.

## 1.2.0 - 2026-12-19

Changes since 1.1.0. `docs/EXPLORER-PARITY.md` says which behaviours were proven on the exe and how.

- Arabic (`language=ar`, or `system` on an Arabic Windows), laid out right to left. Its wording was reviewed by a
  second model (GPT Astra) on 2026-12-18 and corrected; no person who reads Arabic has checked it yet. The layout
  was seen on screenshots from a hosted runner.
- In Arabic, a text that starts with a number reads from the right: the status bar shows "6 من العناصر" with the 6
  at the right, where the sentence starts, not alone at the far left. Latin names such as "Windows (C:)" still read
  left to right. The status bar joins its parts with the Arabic comma "،", and `--help` keeps each option
  (`--install`, `--select <path>`) and the `rexplorer [options] [folder...]` line whole.
- A new install asks whether rexplorer should look for new versions. The box is unchecked; `--check-updates` and
  `--no-check-updates`, or `-CheckUpdates` and `-NoCheckUpdates` in `install.ps1`, answer it ahead of time.
- Update now: in the installed copy, the update notice can download and install the new version. It asks first, No
  by default. It gets `SHA256SUMS.txt` and the bare `rexplorer-<version>-<arch>.exe` from the GitHub release, checks
  the SHA-256 and that the exe is for this PC, and runs it as `--install --quiet` from a new folder inside the
  install folder. Restart rexplorer to use the new version. The files are not code-signed: the checksum catches a
  damaged download, not a bad release.
- Releases also publish the bare exe for each architecture, listed in `SHA256SUMS.txt` and attested.
- If a newer version is already installed, the update notice never installs an older one; a window running as
  administrator offers only the release page.
- An update download gives up after 10 minutes and the wait for its installer after 5. An update folder left by a
  rexplorer that was closed mid-update is deleted at the next start or at uninstall.
- A folder appears without waiting for its icons. Rows show their type's icon first and each file's own icon
  arrives when it is found, away from the window's thread: a file whose icon is slow to read (a large `.exe`, a
  slow drive) no longer holds the folder back or freezes scrolling (1.1.0 read the first screen of icons before
  showing anything).
- Windows' Text size, changed while rexplorer is open: group headers, the tab strip, the address bar and the
  status bar take the new size at once (1.1.0 kept the old height until a restart or a resize). The sidebar grows
  with the text, so its names are no longer cut at 225 %, and a menu's check mark grows too.
- After a display scale change, or a move to a monitor with another scale, the list's icons and the sidebar's
  icons are drawn for the new scale (1.1.0 showed a pale page for some file types and kept the sidebar's old
  artwork).
- The desktop views (`--desktop`, `--desktop-icons`): after Send to > Compressed (zipped) folder the new zip is
  selected and its name opens for editing, as in a folder window.
- Screen readers, heard with NVDA: a Home tile's second line is read once, not twice; Enter on a breadcrumb or
  on a sidebar row says where you are; switching tabs names the tab; the command palette speaks the top result
  as you type and keeps echoing typed letters after an arrow key; after switching to Home the first arrow key
  moves.
- NVDA says where an item stands ("3 of 15") on sidebar rows, Home tiles and recent files, tabs, address crumbs,
  toolbar buttons and command palette results. Each item is now an MSAA object of its own that answers
  IAccessible2's group position, where NVDA reads a position by default in a program without UI Automation.
  Heard in NVDA 2026.3.2's speech log on a hosted runner; nobody has listened yet.
- The command palette names Quick access on Windows Server 2022 (it showed a raw shell path).

**Known gaps.** The full checklist is `docs/EXPLORER-PARITY.md`: 168 behaviours, 148 proven on the exe (WORKS) and 3
more on a scratch install base, 6 built but not proven (UNVERIFIED), 11 PARTIAL.
- Ctrl+Z after a cancelled folder copy leaves the partial folder (undo never deletes what it cannot prove it made).
- Undo does not restore a file overwritten by Replace, does not undo a merged folder, and gives no undo for New,
  rename or shortcuts on a share that reports no file ids.
- A drag out to another program once went undelivered (1 of 4 tries), and a torn-out Home tab once landed in the
  other rexplorer window instead of a new one (1 of 2); neither was reproduced. A drag that does nothing leaves a
  line in `rexplorer.log`.
- With rexplorer as the file manager, Win+E through the desktop helper was proven on a test profile, not yet on a
  registered install.
- `ftp://` is for browsing: copying to or from an FTP folder in rexplorer's window was not proven.
- The desktop icons view (`--desktop-icons`, opt-in) shows the desktop and follows it; of its menu only Send to >
  Compressed (zipped) folder was run, on a hosted runner, and its rename, delete and drops were never run. Run as
  administrator and Empty Recycle Bin were never invoked in testing.
- Update now was tested end to end without the network, never against a real release; the first release it can
  install is the one after 1.2.0.
- Still not fully proven from 1.1.0: the reopen after a restart for an update was not run through a real update;
  Continue in the "You don't currently have permission" question and a share's sign-in box need a person; Restore all
  items was not run on a real Recycle Bin; the sidebar's touch panning was not run on a touch screen.
- The address bar's and the search box's drop-down stays light in a dark theme, its rows overlap at a 225 % text
  size, and it is not mirrored right to left (1.0.0 and 1.1.0 are the same).
- Display scale and Text size: 200 % and 250 %, drags between monitors of different scales and Text size 225 %
  applied by Windows' Settings were shown on hosted runners with a virtual 4K display (#121), not seen by a person
  on a physical display. At Text size 225 % the wider sidebar takes width from the list, and the arrow of the "Open
  rexplorer to" box in Folder options stays small. Fixed or user-set widths do not grow with the text.
- Screen readers: NVDA was heard only through its speech log on a hosted runner; nobody has listened, and Narrator
  was never run. Three smaller things from that log are not fixed: the preview pane's caption is not
  read on its own (selecting a file reads the same name, type and size in the list); a sidebar row was read twice in
  one place; and a toolbar menu opened from the keyboard is announced as "Context menu" with no item selected until
  the first Down, while Alt+P says nothing. A screen reader that does not
  bring its own IAccessible2 support into rexplorer's process gets no position from it.
- Arabic: no person who reads Arabic has checked it; its layout was seen only on screenshots from a hosted runner.
- Not yet tried by a person: Windows 10 (22H2 was never run; Windows Server 2022 stands in for it, #114), OneDrive
  placeholders, an MTP phone, a BitLocker-locked drive, removable media, `\\wsl$` and a Samba share (#117).
  Install, register and uninstall on a clean machine ran on hosted VMs only. An upgrade was run over a real
  1.0.0-rc.2 install, not from one published release to the next and not while rexplorer was the default file
  manager. ARM64 hardware ran only the smoke test's hosted checks, on a GitHub runner.
- The exe is not code-signed, so SmartScreen may warn (#59). The winget submission is pending (#63).

## 1.1.0 - 2026-12-18

Changes since 1.0.0. `docs/EXPLORER-PARITY.md` says which behaviours were proven on the exe and how.

- Screen readers now hear where an item stands ("3 of 12") for tabs, address crumbs, toolbar buttons, sidebar rows,
  Home tiles, pills and recent files, and command palette results.
- In the command palette each result is its own item for a screen reader, and moving with the arrow keys reads the
  highlighted result while typing stays in the search box. A Home tile's second line is read with its name.
- After Send to > Compressed (zipped) folder, the new zip is selected on its own and its name is ready to edit, as
  in Windows Explorer.
- Fixed: the command palette highlighted the result under the mouse pointer as it opened, although the pointer had
  not moved.
- Fixed (in 1.0.0 too): making rexplorer the default file manager, or removing it, could replace or delete the
  setting of another file manager whose name contains "rexplorer", such as Better Explorer.
- Fixed (in 1.0.0 too): `rexplorer --import-explorer --quiet` runs without showing a window, so
  `install.ps1 -Quiet -ImportExplorer` no longer waits forever on an unattended machine.
- Fixed (in 1.0.0 too): a language file named with a region, such as `pt_BR.ini`, `pt-BR.ini` or `PT-br.ini`, is
  used for that language instead of falling back to English.
- Fixed (in 1.0.0 too): `master-install.ps1` never returned after making rexplorer the default file manager. It
  waited for the desktop helper, which keeps running; the install itself was complete. `install.ps1` had the same
  wait after an update.
- The status bar's two view buttons tell a screen reader their action in the interface language (they said "Press"
  in Spanish too).
- Every release is now smoke-tested before it is published, on Windows Server 2025 and Windows Server 2022 (x64;
  2022 has the Windows 10 generation of the shell) and on Windows 11 on arm64 hardware. The arm64 exe had never been
  run on ARM before.
- The release job refuses to publish release notes whose first line does not name the version being released.
- Fixed (in 1.0.0 too, once rexplorer is the default file manager): a program's "Show in folder" (Chrome's, a
  download list's, an editor's "Open file location") opened the folder in rexplorer with nothing selected, and the
  program then hung for over 15 seconds. Now the file is selected and in view, several files end up selected
  together, and the program goes on at once. A tab already at that folder is used when it is the active one.
- A folder you open yourself that Windows refuses ("Access denied") is asked about once more with the window, so
  Windows shows its own "You don't currently have permission" question with Continue, or its sign-in box for a share,
  as in Explorer. Nothing asks for a restored tab, a refresh or a background tab.
- Folder options: "Open Win+E in a new window" (off by default). On, Win+E, the taskbar icon and Start's File
  Explorer open a new window while one is open; a folder opened from another program stays a tab.
- After a restart for an update Windows starts rexplorer again with its tabs (`--restart`), when Windows is set to
  restart apps; never after a crash or a hang.
- The sidebar has a scroll bar when its rows do not fit, as the list does, which also takes touch panning.
- The sidebar fills in within about two seconds of rexplorer starting, also while the machine is busy; it used to wait
  behind other programs for 30 seconds or more. In a narrow window or at a large text size the command bar drops its
  labels, the last first, so More and every other button stay in view (1.0.0 cut them off).
- Security (in 1.0.0 too): text that names a link, such as `scheme:...`, could start the program registered for it,
  whether typed in the address bar, given on the command line or kept in a saved tab. It is refused now ("This is not
  a folder"): rexplorer opens only what Windows calls a folder. From the command line an `http:`, `https:`, `mailto:`
  or `ms-settings:` link or a `shell:AppsFolder` app opens only when it is the only argument, by itself; beside
  anything else it is refused too, and Explorer gets only an `/idlist` line without a path. An unknown `/` switch is
  skipped, as Explorer does (1.0.0 handed the line to Explorer). A name typed in the address
  bar that Windows would read as another file (a trailing dot or space, a stream such as `x.txt:y`, a short 8.3 name)
  is judged as the file Windows opens, so a script in the folder shown is not started that way either. Typing the path
  of a `.zip` or `.rar` browses into it again, a folder of the typed name is opened by its path, and a program typed
  while a ZIP is shown starts in your user folder.
- When the folder a tab shows is deleted, renamed elsewhere or goes with its drive, the tab moves to the nearest folder
  above it that still exists, or This PC, and Back returns to it (1.0.0 stayed on an empty, dead folder). A folder you
  may not read and a share that does not answer stay. A `settings.ini` that cannot be read as settings starts
  rexplorer with the defaults and a message saying so, once; the file is left as it was until you change a setting,
  with a copy in `settings.ini.bad`. A file of comments only, one saved as UTF-16 or in the ANSI code page is read (and
  saved as UTF-8). A copy the shell still runs for rexplorer when its last window closes keeps the process until it
  ends (at most a minute after its last dialog). Inside a ZIP, Open in new tab and Open in new window come right after
  Open; Compress to is not offered on a mapped network drive, and Restore all items no longer reads a listing a reload
  may have replaced. A drop while the list reloads, sorts or filters goes into the folder under the pointer, not the one
  that had that row before (1.0.0 too). Opening Control Panel no longer ends rexplorer (1.0.0 too): its sort order is not
  consistent, and the standard sort gave up on it; every list sorted by the shell now uses a sort that takes any answer.
- A folder's menu in the file list has **Open in new tab** and **Open in new window** right after Open (several folders:
  one tab each, up to 15). While search results show, **Search options** in the command bar picks **Current folder only**
  or **All subfolders** and sets a Kind, Date modified or Size filter in the search box; Sort and View stay. The
  address bar starts a program (with arguments) found in App Paths or on PATH, opens a file or a `http:`, `https:`,
  `mailto:` or `ms-settings:` link typed in it when the text is not a folder, and opens This PC, Network, Control
  Panel, Recycle Bin, Home, Libraries, Desktop, Documents, Downloads, Music, Pictures or Videos by its name (in English
  or in Windows' language; a folder of that name in the current folder wins). A relative name of a file that runs code
  (programs, scripts, app packages, disk images, or what Windows itself calls dangerous) is refused, and an elevated
  window does not take programs from the user's own App Paths. Files and folders on a drive get Windows 11's
  **Compress to** (ZIP, 7z, TAR, Additional options), for any number of items, the sidebar shows **Gallery** under
  Home when Windows has it, the Recycle Bin has **Restore all items** (background menu and More; it restores the items
  a filter hides too), and the address bar has a right-click menu with **Copy address** and **Edit address**. Items in
  the Recycle Bin have no Open in new tab or new window.
- A drag held near the top or bottom edge of the file list, the Home page or the sidebar scrolls it (a list with a
  horizontal scroll bar also at its left and right edges): after 300 ms one row every 60 ms, twice as fast at the very
  edge. The Sort menu has **Collapse all groups** and **Expand all groups**, and a right click on a group's header opens
  a menu with **Collapse group** or **Expand group** for it, as does a double click on the header. No row of a folded
  group is ever selected: folding takes its rows out of the selection, and a drag, Shift+click, Select all or Invert
  selection leaves them out. A
  selected search result, or a recent or favorite file on Home, has **Open file location** in its menu right after
  Open: it opens the folder in the same tab with the item selected, and Back returns to the results (not on an item
  inside an archive). The search box offers your last 20 searches in Windows' own drop-down, which lists them
  alphabetically (kept when you press Enter or open or select a result yourself, not while "Show recently used files"
  is off); the Clear button in Folder options clears them with the recent folders, and another open window no longer
  writes its old list back. A folder row, sidebar row, breadcrumb or Home tile a drag would drop into is marked.
- The Details header has Explorer's column menu: **Size column to fit**, **Size all columns to fit** and **More...**,
  which opens **Choose Details** with every column the folder knows (also **Choose details...** in the View menu while
  Details shows a folder); more than 32 chosen columns now survive a restart. Each column header has a filter drop-down (also
  "Filter by" in the Sort menu) that shows only the items with the chosen values; the status bar says "4 of 6
  items". A filter stays until you clear it or leave the folder, also when you delete every item it shows ("0 of 4
  items"). Group headers show their item count and fold with a chevron.
- This PC shows each drive's free space as Explorer does: under the name a bar of the used part (red when less than
  10 % is free) and "120 GB free of 465 GB". A folder with no remembered view opens This PC in Tiles, grouped as
  Devices and drives, Network locations and Folders, and Network in Tiles grouped by category. The folders Windows 11
  hides in This PC (Documents, Music...) are no longer listed there. Network finds the devices Explorer finds: they
  are collected while the window keeps answering, the status bar says it is searching, and F5 searches again.
- The search box finds text inside files: in a folder the Windows Search index covers, plain words match contents as
  well as names (names are listed first, contents follow), and `content:word` always looks inside. Outside the index
  `content:` reads text files (UTF-8, UTF-16 or the system code page such as Windows-1252, up to 16 MB, never a cloud
  file that is not on the PC). A third check box in Folder options > Search, "Always search file names and contents",
  makes plain words do that outside the index too, also in an elevated search of a whole drive. A search lists
  protected operating system files only when the list would show them (both view settings on); hidden files as
  before. Two folders or files whose names differ only in case (a case-sensitive folder) are both found.
- `*` and `?` work in a search (`*.pdf`, `repo*`, `??.txt`; the pattern must fit the whole name), and so do `OR`,
  `AND`, `NOT` and `-word`, also on filters (`-ext:pdf`). A name hidden by "Hide extensions" is matched by its full
  file name too, so `report.pdf` finds `report`.
- F2 with several items selected renames them all: type one name and every item gets it with (1), (2) and so on,
  each keeping its own extension, and one Ctrl+Z puts every name back, also for a folder renamed with a file inside
  it, in one quick operation for thousands of items. A name already taken is skipped, so nothing is replaced. A name
  too long is refused with a message. Tab in that edit opens the next row's edit for that row alone.
- Right-click any row of the sidebar, including drives, This PC and Network, for the shell's own menu (Properties,
  Eject, Map network drive...), under Open, Open in new tab and Open in new window.
- A bookmark to a share that does not answer no longer empties the sidebar for 42 s: the other rows show at once, and
  such a bookmark, one to a folder that is gone or one to a file keeps its row with a plain folder icon (1.0.0 gave them
  no row). At a large Windows text size, group headers, their chevron, the status bar's view buttons and the check
  boxes grow with the text, a tile is never wider than the list, and This PC opens at the top of its first tile. A
  row's info tip no longer shows the previous folder's tip after a navigation, sort, filter or refresh. Some Spanish
  labels now read as Windows' own.
- Views as Explorer has them. The View menu ends with Compact view (rows 22 px instead of 28, in the list and the
  sidebar) and, below it, Item check boxes, File name extensions and Hidden items, each ticked when on. Folder options >
  View has five more options: hide protected operating system files, always show icons and never thumbnails, compact
  view, the full path in the title bar (file system folders), and the pop-up description when the pointer rests on an
  item (its name when cut off, then type, size and date modified). **Show hidden files no longer shows protected
  system files** (hidden and system, such as `pagefile.sys` or a drive's `$RECYCLE.BIN`): they stay out of the list
  until "Hide protected operating system files" (on by default, as in Explorer) is switched off; a breadcrumb's
  drop-down follows the same two settings. `--import-explorer`
  reads it (`ShowSuperHidden`) with the other four
  (`UseCompactMode`, `IconsOnly`, `CabinetState\FullPath`, `ShowInfoTip`). The folder tree reads the two switches when
  it is first shown, so a change shows there after a restart.
- A folder with no remembered view opens in Large icons when it is your Pictures, Videos, Camera Roll or Screenshots
  folder or inside one. Folder options > View has Apply to Folders (the open folder's view, sort, grouping and columns
  become the default for every file system folder of its type, pictures or general, and what those folders remember is
  forgotten) and Reset Folders (everything remembered and both defaults are forgotten). Both ask first.
- The status bar ends with two buttons, Details and Large icons, the active view marked; not on Home. More starts with
  Undo, Select all, Select none, Invert selection and Properties.

**Known gaps.** The full checklist is `docs/EXPLORER-PARITY.md`: 168 behaviours, 148 proven on the exe (WORKS) and 3
more on a scratch install base, 6 built but not proven (UNVERIFIED), 11 PARTIAL.
- Ctrl+Z after a cancelled folder copy leaves the partial folder (undo never deletes what it cannot prove it made).
- Undo does not restore a file overwritten by Replace, does not undo a merged folder, and gives no undo for New,
  rename or shortcuts on a share that reports no file ids.
- A drag out to another program once went undelivered (1 of 4 tries), and a torn-out Home tab once landed in the
  other rexplorer window instead of a new one (1 of 2); neither was reproduced. A drag that does nothing leaves a
  line in `rexplorer.log`.
- With rexplorer as the file manager, Win+E through the desktop helper was proven on a test profile, not yet on a
  registered install.
- `ftp://` is for browsing: copying to or from an FTP folder in rexplorer's window was not proven.
- The desktop icons view (`--desktop-icons`, opt-in) shows the desktop and follows it; its menu, rename, delete and
  drops were never run. Run as administrator and Empty Recycle Bin were never invoked in testing.
- New in this release and not fully proven: the reopen after a restart for an update was not run through a real
  update; Continue in the "You don't currently have permission" question and a share's sign-in box need a person;
  Restore all items was not run on a real Recycle Bin; the sidebar's touch panning was not run on a touch screen.
- The address bar's and the search box's drop-down stays light in a dark theme, its rows overlap at a 225 % text
  size, and it is not mirrored right to left (1.0.0 is the same).
- Not yet tried by a person: Narrator or NVDA, Windows 10, MTP phones, OneDrive, a move between two monitors of
  different scale, an install on a clean machine, and an upgrade from one release to the next. ARM64 hardware ran
  only the smoke test's hosted checks, on a GitHub runner.
- The exe is not code-signed, so SmartScreen may warn (#59). The winget submission is pending (#63).

## 1.0.0 - 2026-11-14

The first stable release of the 1.x line. Changes since 1.0.0-rc.2. `docs/EXPLORER-PARITY.md` says which behaviours
were proven on the exe and how.

- rexplorer has an icon: an orange crab with a white R, drawn for every size from 16 to 256 pixels by
  `scripts/make-icon.py` ([#18](https://github.com/CodingDiego/rexplorer/issues/18)).
- The sidebar's Favorites lists folders only, your pins first and then the folders you use most, as Explorer does.
  A pinned folder shows a pin. Right-click a pinned folder to unpin it, or a frequent one to pin it or remove it
  from the list. A `.zip` you opened once no longer appears there (Windows counts it as a folder), nor in the jump
  list's Frequent group.
- With rexplorer as the file manager, Win+E opens rexplorer on Windows 11 builds where the shell opens its own
  window whatever the registry says (seen on build 26300). The desktop helper (`--desktop`, started at sign-in by
  `--register`) takes the key.
- A shortcut's arrow keeps its size and place on the small icon after the display scale changes
  ([#33](https://github.com/CodingDiego/rexplorer/issues/33)).
- `--desktop-icons` showed folders the desktop never shows (Downloads, Documents, your own folder, a linked phone),
  because Windows lists them under the desktop's root. It shows only what lies in your Desktop folder and the public
  one, plus the Recycle Bin and the system icons you turned on.
- `--uninstall` asks before it removes the program; `--quiet` (which Settings > Apps passes) skips the question.
- After a crash, the automatic restart opens Home in place of a tab that was still loading when rexplorer crashed,
  so a folder that crashes it cannot do so again at every start. Signing out or shutting down saves the open tabs
  and the window's place.
- A thumbnail is drawn again when its picture changes on disk.
- Pictures inside a `.rar` get thumbnails only up to 256 MB of extracted pictures per folder view, and not at all in
  a solid archive; the rest show their type's icon.
- Closing the window during an extraction lets the extraction finish; an error from it is still shown.
- Security and reliability fixes from the audit before 1.0.0 (`SECURITY.md` lists them): a `.rar` member named like
  a network path could replace a file in the destination; files extracted before a failure, or from an archive on
  an Internet-zone share, missed the Mark-of-the-Web; an `ftp://` password showed in the palette, the titles and
  the name handed to Explorer; a read error on `settings.ini` could empty it at the next save; "Open in Terminal"
  on a folder with `;` in its name ran a second command; an uninstall record could remove folders that were not
  rexplorer's; several crashes and hangs when a folder reloaded, or a second menu opened, while Windows was still
  answering the first request.
- Profile files (`settings.ini`, `session.txt`, `recent.txt`, `window.txt`) are replaced whole, never written in
  place. A theme's `icon_theme` must be a folder name, and `font_size` is limited to 6 to 72.
- Releases: every GitHub Action is pinned to a commit, the build job cannot write to the repository, and the
  published files carry a build provenance attestation.
- `scripts/soak.ps1` deleted its own keep file on runners whose temp path has a short (8.3) form, which made the
  hosted soak fail its wait counts ([#29](https://github.com/CodingDiego/rexplorer/issues/29)).
- After an Explorer switch (`/select,`, `/e,`, `/n`), `-` options on the command line are read as paths, as they
  already were after a path. A program that starts `explorer.exe /select,<path>` without quoting the path could
  otherwise be made to pass `--uninstall --quiet` by a file named that way.
- Tests: Windows now and then asks a copy conflict in its older dialog, which the tests did not answer, so one test
  run waited for a person. They answer both dialogs now. The tests that drive the shell's own UI (folder tree,
  context menus, file operations) run one at a time, and a tree test dispatches its pending messages before it
  destroys the control ([#94](https://github.com/CodingDiego/rexplorer/issues/94); the crash there was not traced).
- Folder options, Connect and the archive password prompt stay inside the screen's work area at every Windows text
  size and display scale. When their content is larger than that (Folder options at Text size 225 % on a small
  screen was taller than the screen), they scroll: a scroll bar, the wheel, and Tab brings the control it lands on
  into view. The palette shows only as many results as the screen has room for
  ([#24](https://github.com/CodingDiego/rexplorer/issues/24), [#33](https://github.com/CodingDiego/rexplorer/issues/33)).
- The list's small icons follow the window's display scale after it changes while rexplorer runs (a new scale, or a
  move to a monitor with another one); they kept the size of the scale rexplorer started at
  ([#33](https://github.com/CodingDiego/rexplorer/issues/33)).
- A focused row that is not selected (Ctrl+arrows, Ctrl+Space) shows an outline once the keyboard is in use, in every
  theme, not only in a contrast theme ([#22](https://github.com/CodingDiego/rexplorer/issues/22)).
- For screen readers: Folder options' check boxes and radio buttons say what they are and whether they are on, and
  its start-folder and delay boxes have names; the New, Sort, View and More buttons say they are collapsed menus;
  the palette's search box has a name, and a recent place such as This PC reads by its name, not its `::{GUID}`;
  the preview caption's two lines report where they are, and the text preview is named by its file
  ([#21](https://github.com/CodingDiego/rexplorer/issues/21)).
- Toolbar and address-bar tooltips follow the Windows text size, a Home tile is never wider than its pane, and
  About names "Windows contrast theme" while one is on
  ([#24](https://github.com/CodingDiego/rexplorer/issues/24), [#23](https://github.com/CodingDiego/rexplorer/issues/23)).
- `REXPLORER_TEXT_SCALE` (a percentage, for tests) stands in for the Windows text size, and the smoke test's new
  `fit` check uses it to lay the app out at 225 % and check that every window fits and scrolls.
- A multi-volume `.rar` (`.part1.rar`, `.part2.rar` and so on) could crash rexplorer now and then while it was
  listed or extracted: at each change of volume the RAR crate (`unrar-ng` 0.7.7) copied 2048 characters from a
  string only as long as the next volume's name. The crate is now built from `vendor/unrar-ng` with that read
  fixed; `VENDORED.md` there says what changed and when to drop the folder. The core tests crashed with an access
  violation in 3 of 47 runs before and in 0 of 60 after.
- Two archive messages were English in every language ("entry not found in archive", "extraction folder is not
  empty"); they come from the string table now
  ([#37](https://github.com/CodingDiego/rexplorer/issues/37)).
- The README's keys table covers the folder tree, the palette and the Folder options and Connect dialogs
  ([#22](https://github.com/CodingDiego/rexplorer/issues/22)).
- After you delete the selection in rexplorer, the row that takes its place is selected (the row after the focused
  deleted one, else the one before it), in search results and in folders, as in Explorer; not on Home and Quick
  Access. In a folder only the reload that follows your own delete does this: when the selected item goes any other
  way (another program, an editor's save, an undo, a move out) or the delete was cancelled, nothing is selected
  ([#88](https://github.com/CodingDiego/rexplorer/issues/88)).
- The sidebar has a This PC row at the head of its This PC section; it opens This PC
  ([#88](https://github.com/CodingDiego/rexplorer/issues/88)).
- A tab torn out and released just beside another rexplorer window opens a window of its own: only a release inside
  that window's visible frame (not its invisible resize border, not a minimized or cloaked window) moves the tab
  there ([#88](https://github.com/CodingDiego/rexplorer/issues/88)).
- The folder tree follows Explorer's "Expand to open folder" option: with it off the tree selects a folder only when
  it already shows it (otherwise nothing), instead of expanding to every folder opened. The profile key
  `expand_to_folder` overrides it. The tree now follows a navigation after the listing has painted, and opens the way
  only to a folder on a fixed or RAM disk with no junction, symbolic link or mount point on the way, or to the
  desktop, This PC, Home, Quick access or the user's files; network, removable and other virtual folders are never
  expanded automatically ([#87](https://github.com/CodingDiego/rexplorer/issues/87)).
- Multi-volume .rar sets have test fixtures, and their tests run everywhere
  ([#43](https://github.com/CodingDiego/rexplorer/issues/43)).
- New automated data-operation checks: Skip pressed in the shell's own conflict dialog (copy, move and drop), the
  dialog's Replace against the flag the other checks use, a drop on a folder, New > Text Document against the copy
  engine, and a cancelled delete ([#26](https://github.com/CodingDiego/rexplorer/issues/26)).
- The desktop helper (`--desktop`) takes a right-click or the menu keys only on the shell's own desktop icon list:
  a window of another program built to look like it (the same window classes) is left alone. The helper asks the
  desktop list for its selection before anything else and shows no menu when the list does not answer within a
  second, and it drops a click or menu key it could not get to within 2 seconds, so clicks taken while Explorer hung
  do not come out later as a run of menus; the calls it makes into Explorer after that first answer (finding the
  desktop's view, building and running the menu) still have no timeout. A Delete chosen in its menu runs in
  Explorer only when Explorer's selection is still exactly the icons the menu was built for. A right-drag released
  while the helper was handing the press back to Explorer no longer leaves the right button down, and a Menu key or
  Shift+F10 whose release the helper missed is no longer swallowed in another window
  ([#60](https://github.com/CodingDiego/rexplorer/issues/60)).
- `--register` always registers the installed copy (`%LOCALAPPDATA%\Programs\rexplorer\rexplorer.exe`), never the
  exe it was started from; without an install it changes nothing and says to install first. Uninstall,
  `--unregister` and `restore-explorer.ps1` undo only what rexplorer writes, whatever their records list: its own
  file names in the install, Start menu and Startup folders, values of the registry keys it writes, and empty keys
  on the way to those. `scripts\install.ps1` in a release
  folder fails with a message instead of trying to build when `rexplorer.exe` is missing, and
  `restore-explorer.ps1 -RestartShell` starts `%WINDIR%\explorer.exe` by its full path
  ([#60](https://github.com/CodingDiego/rexplorer/issues/60)).
- The taskbar jump list opens a drive root (`C:\`) again: its argument kept a quote that broke it.
- A tab whose name holds a line break (an FTP server can send one) is not written to the session file, where it could
  have added lines.
- rexplorer's custom controls read their accessibility requests and their notifications only when rexplorer itself
  sent them; a message another program sends or posts with those ids is ignored. The thumbnail and Home icon results
  wait in the window's own queue, like the other worker results: their messages carry no bitmap handle
  ([#84](https://github.com/CodingDiego/rexplorer/issues/84)).
- When an undo refuses an item that was swapped since, the items the shell then cancelled stay on the undo stack: the
  next Ctrl+Z undoes them. An undo that moves or renames back refuses an item whose old name was taken meanwhile
  before the shell can ask Replace or Skip (a swap made while that dialog waited went unseen)
  ([#84](https://github.com/CodingDiego/rexplorer/issues/84)).
- A clean exit removes the empty crash record (`.seh`) it kept open, so `%LOCALAPPDATA%\rexplorer\crashes` only
  fills on real crashes. The thumbnail worker answers COM and window messages while it waits for work. Search
  results select the row after a delete by the folder view's rule, from the focused row. The packaged context-menu
  commands are left out for Recycle Bin items, told by the item's folder or by a `$Recycle.Bin` folder on the way to
  it, so an item inside a recycled folder opened from the bin gets none either
  ([#84](https://github.com/CodingDiego/rexplorer/issues/84)).
- `ftp://` folders list in rexplorer's own view, with their subfolders and Up. Before, the shell's FTP folder listed
  nothing from the loader thread and the tab fell back to an embedded view that showed a blank page and never
  reached the server. A refused login, or a server that does not answer, now shows an error that names the place.
  `scripts\ftp-check.ps1` proves it against a local server (`scripts\ftp-server.py`)
  ([#36](https://github.com/CodingDiego/rexplorer/issues/36)).
- A password in an address is hidden wherever the address starts (after blanks, a quote or an invisible character,
  inside an error text), with one slash or two of either kind, in any `scheme://`, and when typed raw with a `/` or
  `@` in it. An `@` in a folder name never changes the host of the address that is shown and saved
  ([#36](https://github.com/CodingDiego/rexplorer/issues/36)).
- The fuzz targets build and run on Windows (`--sanitizer none`; `fuzz/src/lib.rs` supplies the coverage section
  bounds the MSVC linker lacked, and a panic now leaves its input in `fuzz/artifacts`)
  ([#57](https://github.com/CodingDiego/rexplorer/issues/57)).
- The debug build's `slow:` lines name the message, the window class and the operation, and cover keyboard
  shortcuts; every build keeps its slowest UI-thread message in the `rexplorer.slowest` window property
  ([#49](https://github.com/CodingDiego/rexplorer/issues/49)).
- `scripts\budgets.ps1` also checks churn reloads (at most 1 a second) and the slowest UI-thread message (100 ms; CI
  1000 ms) ([#48](https://github.com/CodingDiego/rexplorer/issues/48)).
- The soak before a release is one hour with a stated operation count; the script prints its operation counts, and
  the weekly workflow runs that hour ([#29](https://github.com/CodingDiego/rexplorer/issues/29)).

**Known gaps.** The full checklist is `docs/EXPLORER-PARITY.md`: 123 behaviours, 109 proven on the exe (WORKS) and 3
more on a scratch install base, 5 built but not proven (UNVERIFIED), 6 PARTIAL.
- Ctrl+Z after a cancelled folder copy leaves the partial folder (undo never deletes what it cannot prove it made).
- Undo does not restore a file overwritten by Replace, does not undo a merged folder, and gives no undo for New,
  rename or shortcuts on a share that reports no file ids.
- A drag out to another program once went undelivered (1 of 4 tries) and was not reproduced. A drag that does
  nothing leaves a line in `rexplorer.log`.
- With rexplorer as the file manager, Win+E through the desktop helper was proven on a test profile, not yet on a
  registered install of this build.
- `ftp://` is for browsing: copying to or from an FTP folder in rexplorer's window was not proven.
- The desktop icons view (`--desktop-icons`, opt-in) shows the desktop and follows it; its menu, rename, delete and
  drops were never run. Run as administrator and Empty Recycle Bin were never invoked in testing.
- Not yet tried by a person: Narrator or NVDA, ARM64 hardware, Windows 10, an install on a clean machine, MTP
  phones, OneDrive, and a move between two monitors of different scale.
- The exe is not code-signed, so SmartScreen may warn (#59). The winget submission is pending (#63).

## 1.0.0-rc.2 - 2026-11-13

The second release candidate, published as a pre-release. Changes since 1.0.0-rc.1.

- Drops onto the folder tree are recorded like drops on the list: Ctrl+Z undoes the move or sends the copy to the
  Recycle Bin, Ctrl+Y redoes it, and a drag cancelled with Esc records nothing
  ([#87](https://github.com/CodingDiego/rexplorer/issues/87)).
- Undo checks each item's file id again when the shell is about to act on it, and a swapped item
  cancels that item and the rest of the undo ([#84](https://github.com/CodingDiego/rexplorer/issues/84)).
- Worker results (folder loads, search batches, crumb menus, sidebar rows, the tree's selection, archive password
  prompts and errors, the preview pane, the update notice, the browser view) no longer travel as pointers in window
  messages: each window keeps them in its own queue, so a forged message cannot crash rexplorer through them, and a
  result that arrives after its window closed is freed instead of leaked ([#84](https://github.com/CodingDiego/rexplorer/issues/84)).
- Two known gaps of 1.0.0-rc.1 were not bugs. Clicking a selected name again does select the name for renaming
  ([#86](https://github.com/CodingDiego/rexplorer/issues/86)), and Ctrl+C in Windows Explorer does replace a
  clipboard rexplorer set ([#85](https://github.com/CodingDiego/rexplorer/issues/85)); both reports came from the
  test harness.

**Known gaps.** As for 1.0.0-rc.1 below, without the folder tree's undo and the two reports above.
- A swapped item refused by undo also cancels the items after it in the same undo. The re-check was tested without
  the shell's dialogs on screen.
- The accessibility request of rexplorer's own controls and their notifications still carry a pointer, and the
  thumbnail and Home icon messages a bitmap handle, that another program in the same session could forge (see
  `SECURITY.md`).
- Not run live: the update notice, the embedded browser view and image dimensions in the preview pane through the
  new queues, and a right-drag onto the folder tree.

## 1.0.0-rc.1 - 2026-11-13

A release candidate, published as a pre-release. Changes since 0.2.0. Most of them were run on copies of the release
exe with real keyboard and mouse input on 2026-11-12 and 2026-11-13; `docs/EXPLORER-PARITY.md` says which rows were
proven and how, and the release notes list what was not.

**Changed.**
- Backspace goes Back, as in Windows 11 Explorer. It went up to the parent folder before; Alt+Up still does that.
- Long names in the address bar: each parent folder's crumb is capped at about 160 px (scaled with the display and
  text size) and ends with "...", the current folder gets the rest of the space, and a trimmed crumb shows its full
  name in a tooltip.
- New > Shortcut selects the new shortcut without opening a rename, because the shortcut wizard names it.
- The folder tree no longer replaces the sidebar: it sits right of it (or alone when the sidebar is off), and both
  share one width. Ctrl+B toggles only the sidebar; More > Folder tree is a check item. A session that had both on
  now shows both.
- F4 opens the address bar with a dropdown of recent places, newest first (`cmd.address_history`). Ctrl+L and Alt+D
  still open the plain bar.
- Esc in the address bar closes the suggestion list first; a second Esc leaves the bar.
- Tab and F6 leave the preview pane, and other shortcuts no longer fire from inside it (Ctrl+Z in a text preview no
  longer undoes a file operation).

**Added.**
- Undo and redo of Keep-both copies (`x (2)`, `x - Copy`) and of pastes or drops answered with Skip (nothing to
  undo), drops on Home tiles, items made by the context menu's New submenu, paste and drop in `--desktop-icons`, and
  Delete in the `--desktop` helper (done inside Explorer, so Explorer's own Ctrl+Z on the desktop undoes it). Undo
  touches only an item it can prove it made or moved.
- Alt or F10 alone moves the focus to the command bar, and back.
- Press and hold Back or Forward (or Down on a focused one) opens the history menu.
- Home: the Recent, Favorites and Shared pills are keyboard stops (Down from the tiles, Left and Right, Space or
  Enter); a drag from Home shows the dragged entry's icon.
- Dropping a tab on another rexplorer window moves it there.
- Multi-volume .rar sets open from their first part; a middle part or a missing part gives a clear message, and a
  member cut off by a missing part is not left half-written.
- F2 or Rename inside a .rar explains that archives are read-only.
- A native crash also gets a short `.txt` report (written at the next start), beside its minidump.
- Right-to-left layout for a language file that declares `direction=rtl` under `[meta]`. No right-to-left
  translation ships yet.
- New text, in English and Spanish: `err.archive_readonly`, `err.rar_middle_volume`, `err.rar_volume_missing`.
- Engineering: three more fuzz targets (search query, update response, session and folders files), seed corpora,
  hostile-input tests; CI builds with the minimum supported Rust (`msrv` job) and runs the performance budgets on
  every pull request; a weekly "Fuzz and soak" workflow; `#![deny(clippy::unwrap_used, clippy::expect_used)]` outside
  tests in both crates; `budgets.ps1` times start to the first paint through window properties the app sets.

**Fixes.**
- Rename could rename the wrong file (data loss, present in 0.2.0). In a window with Back history, each character
  typed in the rename box went Back, and Enter then renamed the item at the same position in the folder now shown.
  Typing no longer navigates, and the rename always applies to the item it was opened on.
- Libraries and .zip folders showed rows without names; library rows could not be opened and Ctrl+C on a zip member
  did nothing.
- Opening Libraries in an icon view could crash rexplorer. The thumbnail and preview workers now run in
  single-threaded apartments.
- The address text being typed was replaced by the current path whenever the folder refreshed.
- A rename box stayed open after its file was deleted by another program, and closing it then raised an error box.
  The box now closes and nothing is renamed.
- In the Recycle Bin, the Name column showed each item's full original path.
- A click on a sidebar row left the keyboard focus in the file list.
- Packaged-app menu entries (such as Open with Code) appeared on Recycle Bin items.
- Every undo of a delete left an orphan `$I` record in the Recycle Bin.
- A drop that did nothing (a right-drag menu closed with Esc) was recorded, so the next Ctrl+Z could act on it.
- Undo of a copied folder checks the folder's file id instead of trusting its name.
- Search results lost the chosen sort on F5 and after an undo.
- The folder tree did not follow the current folder past the first level.
- Hardening: one internal window message no longer carries a pointer, a cross-thread call can no longer reach the
  Home drag image, and an oversized crash record is deleted unread.
- New from the context menu on the Desktop root could open the rename on another item (unit-tested; New was run
  live in an ordinary folder).
- A library's own rows could still show without names: the rebind to the window thread only probed one kind of name.
- Opening a Quick Access folder from the folder tree pushed two history entries.
- Undo took a moved folder for a copy, and recycled it, when something had re-created its old path. A landed item is
  now a copy only while its source is unchanged; the moved source itself is only ever moved back; a copied empty
  folder is never undone.
- The update notice could not parse a pre-release version, so a release candidate would never have announced 1.0.0.
- The Recycle Bin, This PC and Network are sorted off the window thread again. A trimmed crumb's tooltip could show
  the previous folder's name. Empty text no longer reaches the text measuring calls in the address bar and Folder
  Options.
- Not run on the exe: the address text is redacted after a failed refresh; packaged-app entries are also kept off
  Recycle Bin items on shares, `\\?\` paths and mounted volumes.
- Release: a tag with a hyphen is published as a pre-release and not as latest; the weekly fuzz job pins its tool.
- `soak.ps1` allows GDI growth only for the pastes made between its baseline and end samples.
- The winget manifests carry the real v0.2.0 URLs and hashes (schema 1.6.0).

**Known gaps.** As in the release notes: 103 behaviours of `docs/EXPLORER-PARITY.md` were proven on the exe (and 3
more on a scratch install base), 13 are built but not proven, 4 are partial.
- Drops onto the folder tree are not undoable. Ctrl+Z after a cancelled folder copy leaves the partial folder (undo
  never deletes what it cannot prove it made). After Delete in search results no row is selected.
- After Ctrl+C in rexplorer, Ctrl+C in Windows Explorer did not replace the clipboard (seen twice, cause unknown).
  Click-again rename puts the caret at the click instead of selecting the name.
- Not run for this release: the 15-minute soak, the local smoke and budget scripts (CI runs smoke and budgets), the
  fuzz targets, and multi-volume .rar (no WinRAR fixture; two tests are ignored).
- Several internal window messages still carry a pointer another program in the same session could forge; undo does
  not re-check a file's identity while the shell's confirmation dialog is open (see `SECURITY.md`).
- FTP stays deferred (#36). The exe is not code-signed (#59). The winget submission is pending (#63). No app icon yet
  (#18).

## 0.2.0 - 2026-11-12

Changes since 0.1.4. The release notes of this version (`.github/release-notes.md` at the tag) carry its Known gaps;
`docs/EXPLORER-PARITY.md` marks what was proven on the exe (WORKS) and what is built but not yet tried (UNVERIFIED).

**Changed.**
- `--install` is a standalone install: the program, a Start menu shortcut and a Settings > Apps entry, and no folder,
  drive, App Paths or Startup change. Making rexplorer the default file manager is `--register` (More > Make
  rexplorer the default file manager), journaled in `takeover.txt`; `--unregister` (More > Give folders back to
  Windows Explorer) and uninstall revert it. `--register` and `--unregister` take `--quiet` and exit 0, 1 or 2, and
  honour the test registry base.
- `scripts\install.ps1` installs the program only; new `scripts\master-install.ps1` installs and makes rexplorer the
  default after a `.reg` backup of the keys it changes; new `scripts\restore-explorer.ps1` puts Windows Explorer back
  without a working rexplorer.exe. All three take `-Quiet` and `-WhatIf`.

**Added.**
- Undo and redo (Ctrl+Z, Ctrl+Y) of rename, new items, delete to the Recycle Bin, paste and drops on the list.
- Drag and drop: the shell's drag image, right-button drag, drops on the sidebar, breadcrumb, tabs and Home tiles,
  drag from Home and from search results, cut items shown faded.
- Tabs: drag to reorder, tab menu, tear out to a new window, restore tabs.
- Views: four icon sizes, List, Tiles and Content, Ctrl+wheel through all views, column chooser, group by any
  column, and each folder's view, sort, group and columns remembered (`folders.txt`).
- Keys: Ctrl+Shift+N, Ctrl+N, Ctrl+Enter, F3 / Ctrl+E, F4, F6, F11, Ctrl+I, Ctrl+Shift+C, Ctrl+numpad Plus, Tab and
  Shift+Tab between panes, Esc to cancel a cut. The sidebar, tab strip and Home page work from the keyboard.
- Details pane (Alt+Shift+P), address autocomplete, back and forward history menus, icon overlays, `theme=system`,
  Libraries and Recycle Bin rows, search results with icons, selected size in the status bar.
- High contrast: with a Windows contrast theme on, every custom surface uses the system colors.
- Screen readers: the custom controls expose MSAA.
- `--desktop-icons`: an opt-in view of the desktop's icons in a rexplorer window.
- Spanish, chosen by Windows' language or `language=es`.
- Desktop menu: right-drag on desktop icons, and Shift+F10 or the Menu key on the desktop.
- Taskbar: one AppUserModelID (`CodingDiego.rexplorer`) for the process, its windows and the installed Start
  shortcut, and a jump list with Frequent and Recent folders and a New window task.
- Paste shortcut in the background menu; Run as administrator (and Ctrl+Shift+Enter) on programs.
- Breadcrumb dropdowns for every shell folder (This PC, Network, shares, Control Panel), listed in the background,
  and the folder icon's dropdown of the desktop's places, which reaches Control Panel and Libraries.
- Cloud file marks from the file attributes: online-only and always kept on this device.
- cargo-fuzz targets for the settings, theme, language, command-line and archive-name parsers in `fuzz/`.
- Search filters in Explorer's syntax, with English and Spanish keys: `kind:`, `date:`, `size:`, `ext:` and quoted
  phrases, for the walk, the Windows Search index and the volume index alike.
- Encrypted .rar: a password prompt (kept in memory only while the archive is shown, never written to disk).
- Archive members can be dragged out to other programs (extracted to a per-process temp folder first).
- `%ENV%` names in the address bar.

**Fixes.**
- Rename selects the name without its extension.
- A clipboard change only re-evaluates Paste.
- Pin and Unpin run in the background, one at a time.
- As-you-type search starts at 2 characters; Enter searches any text.
- A change notification no longer restarts an armed timer, so a folder written every few milliseconds still
  reloads about once a second.
- Refresh and sort keep the selection on the exact same names and keep the Shift+click anchor on the focused item.
- The volume index is built per drive outside the cache lock.
- Back while a folder is still loading returns to the folder you were on; it used to do nothing.
- On search results, entering the searched folder's path in the address bar opens that folder instead of searching
  again.
- The preview pane no longer crashes the window when the selected entry has no detail line (seen on Home).
- Folder options and Connect make their own font: a text size change while they are open no longer leaves them
  with the main window's deleted one.
- Copy, Cut and Paste no longer leave a thread behind each time (the Work Folders context-menu handler on Windows 11
  started one per use; a 15-minute soak grew from 50 to 144 threads).
- Rename: after Tab renamed one row and moved on, Shift+Tab back edited the old name.
- Undo: Ctrl+Z after a paste from a folder row's menu, after any paste from a folder under %TEMP%, and after
  Create shortcuts here did nothing.
- The first click on a Date or Size header sorts newest or largest first, as Explorer, and headers show a hover
  fill (#76, #79).
- Home: a right-button press never started a drag.
- Down on the toolbar's More button did nothing.
- The item menu listed rexplorer's pin entry and the shell's own.
- Properties on search results from several folders did nothing; it opens one sheet for all of them.
- An indexed search in a moved Documents folder found nothing.
- Paths over 260 characters: rename failed (the shell's rename stops there) and Delete failed without asking;
  Delete there now asks to delete permanently, since the Recycle Bin cannot take such paths.
- The address box, search box, file list and text preview had no accessible name.
- A crash relaunch split an argument that ended in a backslash.
- Extraction counted a link entry that unrar refused without an error as extracted.
- Spanish: four Folder options labels were clipped, and the details pane's values overlapped long labels.

**Known gaps.** As in the release notes: 61 behaviours of `docs/EXPLORER-PARITY.md` were proven on this build (and
3 more on a scratch install base), 44 are built and unit-tested but not yet tried on the exe, 10 are partial.
- Not yet tried by a person: Narrator or NVDA, a Windows contrast theme, Text size above 100% and other display
  scales, two monitors, ARM64 hardware, Windows 10, and the jump list on the taskbar itself (checked in its file).
- Cloud marks were never seen on real OneDrive placeholders, and show only in Details and List. Run as
  administrator was never invoked in testing.
- MTP phones open in an embedded Explorer view; rename in search results is unverified.
- The exe is not code-signed, so SmartScreen may warn.

## 0.1.4 - 2026-10-11

Lower CPU use and quicker responses: rexplorer no longer reloads a folder on every change notification, preloads
less, and keeps slow shell work off the window's thread.

**CPU and latency.** Measured on the developer's machine against 0.1.1.
- Change notifications (#11): a folder whose files keep changing reloads at most once a second, and not at all while
  the window is minimized. Idle CPU is about 7x lower.
- Sidebar (#12): rebuilt every 30 seconds while shown instead of every 5, and right away when a drive is added or
  removed.
- Hover preview (#9): only text files and light images are loaded ahead, only once the pointer has stopped, and
  only while rexplorer is the active window.
- Preview pane (#10): showing the same file again keeps its preview handler.
- Home (#13): built faster at startup, icons repaint in batches.
- First launch (#14): Windows' system icons are exported only when the theme uses them. First-launch CPU went from
  about 4.5 s to 0.5 s.
- Icons view (#15): heavy types show icons instead of rendered thumbnails.
- Open terminal (#16): starts in the background.
- From the #17 backlog: sorting on the load thread with cached cell text and icons; tab switches reload only
  changed folders; fewer and cheaper thumbnails; Copy, Cut, Paste, Delete and Properties no longer load every
  shell extension; superseded navigations and searches stop early; a second launch waits for a busy first window.

**Fixes.**
- Sorting keeps the selection on the same files, and no longer leaves thumbnails on the wrong files in the Icons
  and Thumbnails views.
- Open terminal finds Windows Terminal installed outside the Store on PATH, and never runs a `wt.exe` found through
  the browsed folder.

## 0.1.3 - 2026-10-10

rexplorer's context menu on the desktop.

- A small helper (`rexplorer --desktop`, one per sign-in) shows rexplorer's menu when you right-click the desktop:
  the shell's verbs on icons, and View, Sort by, Refresh and Paste plus the shell's background verbs on the
  background. Explorer still draws the desktop, the taskbar and Start. Install adds a Startup shortcut for it.
- Install and uninstall close a running helper before they replace or remove the exe, and start it again afterwards.
  Roll back also removes or restores the Start menu and Startup shortcuts.
- Not covered in this release: right-dragging desktop icons, and Shift+F10 or the Menu key on the desktop.

## 0.1.2 - 2026-10-10

A safer installer: it warns before it changes anything, and a failed install can be rolled back.

- `--install` always asks first. The warning says it replaces Windows Explorer for folders, drives, Win+E and the
  taskbar's File Explorer. No is the default; answering No exits with code 2 and changes nothing.
- If the install fails partway, a dialog offers Roll back (the default) or Keep changes. Roll back restores the
  registry values, the previous exe, `install.txt` and the Start menu shortcut.
- An update keeps the previous exe aside until the install succeeds.

## 0.1.1 - 2026-10-10

Bug fixes from using rexplorer as the daily file manager.

- Box selection (#5): in Details view, a drag from a row's Date, Type or Size column draws a selection rectangle.
- Delete on Home's cloud files (#3): no error; Delete beeps and the command bar's Delete is disabled.
- New tab (#6): Ctrl+T and the tab strip's + open the start place.
- Launch (#4): a plain launch opens the start place, as Explorer does. View and pane widths still come from the
  last session.
- Shift+F10 and the Menu key open the context menu in the file list, and on Home under the focused item.
- "Always underline" in single-click mode underlines item names only.
- Edits to `settings.ini` keep the file's line endings and spacing.

## 0.1.0 - 2026-10-10

First public release: a Rust and Win32 file manager that replaces Windows Explorer's folder windows.

- Tabs, Home page with Quick Access tiles, search as you type, Icons and Thumbnails views with real image
  thumbnails, preview pane, RAR archives browsed in place, FTP connections, Folder options dialog with
  Explorer-compatible settings and custom shortcuts, and a fallback to the embedded Explorer view for anything it
  cannot list.
- `--install` makes it the default file manager for your user without administrator rights; `--import-explorer`
  copies your Explorer settings; `--uninstall` undoes the install.
- Security fixes from a whole-project review: RAR path traversal guard and libunrar 7.21, Mark-of-the-Web kept on
  extracted files, out-of-process preview handlers, FTP passwords never shown or saved, and no elevated folder
  windows unless `--elevated` is passed.
- Builds come from GitHub Actions; `SHA256SUMS.txt` lists the checksums. The exe is not code-signed.
