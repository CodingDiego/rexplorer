rexplorer 1.6.0 follows 1.5.0 in the 1.x line. It adds editing a file's title, tags, rating and other properties in the details pane, lets screen readers and other assistive tools act on rexplorer's own controls, asks Windows to unlock a drive locked by BitLocker, and fixes the desktop icons view. It replaces Windows Explorer's folder windows; the desktop, the taskbar and Start stay Explorer's. The changes are listed in full in `CHANGELOG.md` under 1.6.0.

**If an earlier version did not start, use this one.** Every release up to 1.2.1 needed the Visual C++ Redistributable.
Without it Windows showed "MSVCP140.dll was not found" and rexplorer never opened. The runtime is now inside the exe,
so nothing else has to be installed.

**If you use 1.0.0, update.** The reasons in 1.1.0's notes still hold: in 1.0.0, text that names a link could start
the program registered for it, and making rexplorer the default file manager could change the setting of another
file manager whose name contains "rexplorer". Both are fixed since 1.1.0 (`CHANGELOG.md`, 1.1.0).

**If you use 0.2.0, update.** 0.2.0 can rename the wrong file. In a window with Back history, each character typed
in the rename box sends the window Back, and Enter then renames whatever item sits at the same position in the
folder now shown. This is fixed since 1.0.0-rc.1: typing no longer navigates, and a rename always applies to the
item it was opened on (22 of 22 live renames after the fix).

**The easy way.** Download `rexplorer-setup-1.6.0-x64.exe` (`-arm64` for ARM PCs), double-click it, check the options you
want and choose Install. To open folders with rexplorer, check "Make rexplorer the default file manager". The file is
not signed, so Windows SmartScreen may warn first.

**Download.** The setup file, `rexplorer-setup-<version>-x64.exe` or `-arm64.exe`; two zips, `rexplorer-<version>-x64.zip` and `rexplorer-<version>-arm64.zip`, and
the exe of each on its own: `rexplorer-<version>-x64.exe` and `rexplorer-<version>-arm64.exe`, the same bytes as in
the zips. The arm64 build is cross-compiled. Before it publishes, the release job runs the smoke test on Windows
Server 2025 and Windows Server 2022 (x64; 2022 has the Windows 10 generation of the shell) and on Windows 11 on arm64
hardware; on 2022 and arm64 it runs the hosted subset, without the checks that need real input or a known machine.
`SHA256SUMS.txt` lists the zips, the exes inside them with their folder (`rexplorer-<version>-x64/rexplorer.exe`) and
the bare exes and setup files, which are the same bytes; check a download with `Get-FileHash` against it.
`rexplorer-<version>.sigstore.json` is the build's Sigstore attestation, which Update now checks from 1.5.0 on
(Security, below). None of the files is code-signed.

**Install.** `rexplorer.exe --install` installs the program for your user (Explorer still opens folders),
`--register` makes it the default file manager, `--unregister` gives folders back, `--uninstall` removes it and asks
first. The zip's `install.ps1`, `master-install.ps1` and `restore-explorer.ps1` do the same from PowerShell.
`docs/USER-GUIDE.md` walks through each step.
- A new install now asks whether rexplorer should look for new versions; the box is unchecked. `--check-updates` or
  `--no-check-updates` with `--install`, or `-CheckUpdates` or `-NoCheckUpdates` with `install.ps1`, answer it ahead
  of time. An install over an installed copy does not ask and keeps the setting.
- To upgrade from 1.1.0 or older, run the new `rexplorer.exe --install` (or `install.ps1`) as before. The update
  notice of 1.1.0 and older only opens the release page.
- From 1.2.0 on, the notice in the installed copy can install a newer release itself (Update now, below). That works
  only toward a release that also publishes the bare exe, which 1.2.0 was the first to do, so 1.2.1 is the first
  release that 1.2.0's Update now can install.
- The Update now of 1.2.0 to 1.4.1 reads this release as it read the earlier ones: its files and
  `SHA256SUMS.txt` have the same form. From 1.5.0 on, Update now also needs the release's attestation; this is the
  first release that 1.5.0's Update now can install.

**New since 1.5.0.**
- The details pane (Alt+Shift+P) edits what a file keeps about itself: title, subject, tags, authors, comments and
  rating. Click a value, or press Enter or F2 on it; Enter writes it into the file, Esc leaves the file as it was.
- Screen readers and other assistive tools can act on the tabs, sidebar, address bar, Home, toolbars, status bar and
  command palette directly, through UI Automation: select a tab, open a place, open a button's menu.
- Opening a drive locked by BitLocker brings up Windows' unlock prompt, and the status bar says the drive is locked.
  It showed an empty folder before, while Explorer opened error windows.

**Fixes since 1.5.0.**
- The desktop icons view (`--desktop-icons`): a file made just as it starts now shows, its icon list has a name for
  screen readers, and Rename always opens the name for editing.
- Making rexplorer the default no longer claims programs that start `explorer.exe` by name; that never worked, and
  they still open Explorer. The key older versions wrote is removed when folders are given back.
- The column headings in Rename several and Sync folders are readable in the dark theme.

**New in 1.5.0, since 1.4.1.**
- A Settings button (the gear at the right end of the top bar, Alt+S) holds what is about rexplorer itself: updates,
  Folder options, the settings folder, Make rexplorer the default file manager, Install or Uninstall, and About.
  These moved there from More.
- Check for updates... in that menu asks GitHub when you choose it and says what it answered; a newer version can be
  installed from the same window. The daily check stays off until you turn it on, and rexplorer makes no update
  request otherwise.
- Update now installs only a release it can prove was built by this repository's release workflow at that version's
  tag (Security, below). When it fails, a window says why.
- Send via Bluetooth in a file's right-click menu, on the desktop too: pick a paired phone or computer, accept on
  it, and a window shows the progress with a Cancel button. Not yet tried with a real device (Known gaps).
- With the Windows Search service off, Gallery lists the pictures of your Pictures library, newest first. It was
  empty.
- Selected files, folders and tabs are one clean shape in every view, the sidebar, Home and the bars, with a single
  ring where the keyboard is. Menus show the current entry filled and give rows more room.
- A file's right-click menu starts with Open and its group, as in Explorer.

**Fixes in 1.5.0.**
- Share in a file's right-click menu, on the desktop too, opens the Windows share sheet. It did nothing before.
- Delete no longer takes the window over: its confirmation and progress are windows of their own, as in Explorer.
- Menus and submenus no longer flicker, or flash light in the dark theme, as they open.
- A command a program adds to the right-click menu in both the old and the Windows 11 way is listed once.
- Pressing Back or Forward and letting go away from the button no longer navigates.
- In the icon views a long name's second line is no longer cut at the bottom of the window.
- `--install`, `--uninstall`, `--register`, `--unregister`, `--import-explorer` and the setup window, started from
  an administrator's terminal, run without those rights for the account signed in to Windows; where they cannot,
  they change nothing and exit with 1. Not yet run from an administrator's terminal (Known gaps).
- A settings, theme or session save is tried again when another program holds the file for a moment.
- An install or update that is interrupted no longer leaves the install folder without `rexplorer.exe`.
- `rexplorer.exe` loads Windows' DLLs from System32 only: a DLL planted next to a downloaded setup exe is not loaded.

**New in 1.4.1, since 1.3.0.**
- A setup window (the setup file, or `rexplorer --setup`): check boxes for making rexplorer the default file manager,
  copying Windows Explorer's settings, looking for new versions and opening rexplorer at the end.
- Dual pane (F9): two lists side by side, copy and move between them, Compare folders (Shift+F9) and Sync (Ctrl+F9).
- SFTP: `sftp://user@host/folder` in the address bar, over the OpenSSH Client that ships with Windows.
- Rename several (Shift+F2) with a preview, Find duplicates, Disk usage as a treemap, and tags and notes on files.
- A SHA-256 column, "Verify copies after Paste", previews of FTP files, and Esc or Stop for a folder that is slow to open.
- A new look measured from the text, visible keyboard focus everywhere, an All tabs button, rexplorer's own
  suggestion lists, and a new icon.

**Fixes in 1.4.1.**
- Menus and submenus no longer open blank white until the pointer passes over them. Windows sometimes left a menu
  unpainted after its fade-in; seen on Windows build 26300.
- The desktop's right-click menu opens in 15 to 33 ms, measured on one PC, instead of about 180 ms, and no longer takes
  seconds the first time. Its first icons are no longer black in the dark theme.
- An update no longer leaves the desktop without rexplorer's menu when the old helper is slow to close.
- Paste no longer does nothing when another program holds the clipboard for a moment.

**New in 1.3.0, since 1.2.1.**
- "Show files from Office.com" (Folder options, and Home's right-click menu; `show_cloud_files`, on by default). Off, Home
  hides the cloud files of your Microsoft account, including files other people shared with you. Importing Explorer's
  settings takes over Explorer's own choice.
- Delete on a Home row the shell cannot delete, such as a file shared with you, takes the row off Home; it only
  beeped before. Ctrl+Z brings it back, and Clear in Folder options brings back every hidden row. The file itself is
  not touched.

**Fixes in 1.3.0.**
- rexplorer starts on a Windows without the Visual C++ Redistributable. Every earlier release needed it and showed
  "MSVCP140.dll was not found" instead of starting. The runtime is now inside the exe.
  Shown on hosted runners with those DLLs taken away, x64 and arm64: 1.2.1 hung there, this build installed and opened.

**New in 1.2.1, since 1.2.0.**
- A command bar menu (New, Sort, View, Search options, More) opened with Enter, Space or Down, or by a screen reader,
  opens with its first entry selected, as in Explorer, so the screen reader names it. Down on Back or Forward does
  the same for their history menu. Opened with the mouse, a menu still has nothing selected.
- Alt+P and Alt+Shift+P tell a screen reader which pane is now shown or hidden ("Preview pane shown", "Details pane
  hidden"), wherever the focus is. The Spanish and Arabic sentences were not read by a person.

**New in 1.2.0, since 1.1.0.**
- Arabic (`language=ar`, or `system` on an Arabic Windows), laid out right to left. A text that starts with a number
  reads from the right ("6 من العناصر" in the status bar), Latin names such as "Windows (C:)" still read left to
  right, and `--help` keeps each option whole. Its wording was reviewed by a second model (GPT Astra) and corrected;
  no person who reads Arabic has checked it yet. The layout was seen on screenshots from a hosted runner.
- Update now: with the update check on, the notice in the installed copy can download and install the new version.
  It asks first, No by default. It gets `SHA256SUMS.txt` and the bare exe from the GitHub release, checks the
  SHA-256 and that the exe is for this PC, and installs it; restart rexplorer to use the new version. It never
  installs a version older than the one installed, and a window running as administrator offers only the release
  page. A download gives up after 10 minutes and the wait for its installer after 5; a folder left by a rexplorer
  closed mid-update is deleted at the next start or at uninstall.
- NVDA says where an item stands ("3 of 15") on sidebar rows, Home tiles and recent files, tabs, address crumbs,
  toolbar buttons and command palette results. (1.1.0 gave this position to UI Automation clients, which NVDA does
  not read for rexplorer's controls.)
- The desktop views (`--desktop`, `--desktop-icons`): after Send to > Compressed (zipped) folder the new zip is
  selected and its name opens for editing, as in a folder window.

**Fixes in 1.2.0.**
- A folder appears without waiting for its icons: each file's own icon arrives when it is found, so a file whose
  icon is slow to read (a large `.exe`, a slow drive) no longer holds the folder back or freezes scrolling. 1.1.0 read
  the first screen of icons before showing anything.
- Windows' Text size, changed while rexplorer is open: group headers, the tab strip, the address bar and the status
  bar take the new size at once (1.1.0 kept the old height until a restart or a resize). The sidebar grows with the
  text, so its names are no longer cut at 225 %, and a menu's check mark grows too.
- After a display scale change, or a move to a monitor with another scale, the list's and the sidebar's icons are
  drawn for the new scale (1.1.0 showed a pale page for some file types and kept the sidebar's old artwork).
- Heard with NVDA: a Home tile's second line is read once, not twice; Enter on a breadcrumb or a sidebar row says
  where you are; switching tabs names the tab; the command palette speaks the top result as you type and keeps
  echoing typed letters after an arrow key; after switching to Home the first arrow key moves.
- The command palette names Quick access on Windows Server 2022 (it showed a raw shell path).

**Security.** Update now is the one place where rexplorer downloads and runs a program. It does so only after your click
and a Yes, only in the installed copy and never in a window running as administrator, and only for a version newer
than both the running and the installed copy. From 1.5.0 on the exe must pass two checks. It is listed once in the
release's `SHA256SUMS.txt` with a matching SHA-256 and is an exe for this PC. And the release's
`rexplorer-<version>.sigstore.json` proves that this repository's release workflow built exactly those bytes at the
tag of that version, and that the signature is in Sigstore's public log. There is no override: a release without the
bundle, or with one that does not verify, installs nothing. Replaced release files and an older release offered as a
newer one are refused. It does not prove who pushed the tag: whoever can push a `v*` tag to the repository can publish
a release that Update now installs. The files are not code-signed, and releases 1.2.0 to 1.4.1 check the SHA-256 list
only. `SECURITY.md` and the README's "Update check" say exactly what is requested and how.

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

**Reporting problems.** Open an issue at https://github.com/CodingDiego/rexplorer/issues with the steps, what you
expected and what happened, your Windows version, and `rexplorer.log` from `%APPDATA%\rexplorer` if it has lines
from that time (it holds no file paths). After a crash, `%LOCALAPPDATA%\rexplorer\crashes` holds a `.dmp` and a `.txt`; attach them only
if you are comfortable sharing them (`SECURITY.md` says what they contain). Report security problems privately, as
`SECURITY.md` describes.

**Roadmap.** `VERSION-1-X.md` lists what the 1.x line still needs; each item has an issue (#71).

The binary is built by GitHub Actions from the tagged commit, twice, and the job fails if the two builds differ.
A release is published only from a tag on `master`, after the app's own verifier has accepted its exes.
