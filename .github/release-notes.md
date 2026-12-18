rexplorer 1.1.0 follows 1.0.0, the first stable release of the 1.x line. It replaces Windows Explorer's folder windows; the desktop, the taskbar and Start stay Explorer's. The changes are listed in full in `CHANGELOG.md` under 1.1.0.

**If you use 1.0.0, update.** In 1.0.0, text that names a link, typed in the address bar, given on the command line
or kept in a saved tab, could start the program registered for it, and making rexplorer the default file manager
could change the setting of another file manager whose name contains "rexplorer" (see Security below).

**If you use 0.2.0, update.** 0.2.0 can rename the wrong file. In a window with Back history, each character typed
in the rename box sends the window Back, and Enter then renames whatever item sits at the same position in the
folder now shown. This is fixed since 1.0.0-rc.1: typing no longer navigates, and a rename always applies to the
item it was opened on (22 of 22 live renames after the fix).

**Download.** Two zips: `rexplorer-<version>-x64.zip` and `rexplorer-<version>-arm64.zip`. The arm64 build is
cross-compiled. Before it publishes, the release job runs the smoke test on Windows Server 2025 and Windows Server
2022 (x64; 2022 has the Windows 10 generation of the shell) and on Windows 11 on arm64 hardware; on 2022 and arm64
it runs the hosted subset, without the checks that need real input or a known machine. `SHA256SUMS.txt` lists both zips and both exes, the exes with their folder
(`rexplorer-<version>-x64/rexplorer.exe`); check a download with `Get-FileHash` against it. The published files also
carry a build provenance attestation.

**Install.** `rexplorer.exe --install` installs the program for your user (Explorer still opens folders),
`--register` makes it the default file manager, `--unregister` gives folders back, `--uninstall` removes it and asks
first. The zip's `install.ps1`, `master-install.ps1` and `restore-explorer.ps1` do the same from PowerShell. To
upgrade, run the new `rexplorer.exe --install`. `docs/USER-GUIDE.md` walks through each step.

**New since 1.0.0.**
- Search finds text inside files: in a folder the Windows Search index covers, plain words match contents as well as
  names, and `content:word` always looks inside. `*` and `?`, `OR`, `AND`, `NOT` and `-word` work. The search box
  offers your last 20 searches, and **Search options** picks Current folder only or All subfolders and a Kind, Date
  modified or Size filter.
- **Show hidden files no longer shows protected system files** (such as `pagefile.sys`): they stay out of the list
  until "Hide protected operating system files" (on by default, as in Explorer) is switched off.
- Details has Explorer's column menu (Size column to fit, Size all columns to fit, More... for Choose Details), a
  filter drop-down on each column header, and group headers with their item count that fold with a chevron, with
  Collapse all groups and Expand all groups in the Sort menu.
- The View menu has Compact view, Item check boxes, File name extensions and Hidden items. Folder options > View has
  five more options, and Apply to Folders and Reset Folders. Your Pictures and Videos folders open in Large icons. The
  status bar has Details and Large icons buttons.
- This PC shows each drive's free space with a bar, in Tiles grouped as Devices and drives, Network locations and Folders. Network finds the
  devices Explorer finds.
- A folder's menu has Open in new tab and Open in new window; a search result or a recent file on Home has Open file
  location. Files and folders on a local drive get Windows 11's Compress to (ZIP, 7z, TAR). The Recycle Bin has
  Restore all items, which also restores the items a filter hides. The address bar has Copy address and Edit
  address. Sidebar rows have the shell's own menu (Properties, Eject, Map network drive...) when Windows answers for
  them. The sidebar shows Gallery when Windows has it.
- The address bar starts a program found in App Paths or on PATH, opens a file or an `http:`, `https:`, `mailto:` or
  `ms-settings:` link typed in it when the text is not a folder, and opens This PC, Downloads and the other known
  places by name.
- F2 with several items selected renames them all, with (1), (2) and so on, and one Ctrl+Z puts every name back.
- A drag held near the edge of the list, Home or the sidebar scrolls it, and the folder a drag would drop into is
  marked.
- A folder you open that Windows refuses ("Access denied") is asked about again, so Windows shows its own "You don't
  currently have permission" question, or its sign-in box for a share.
- When the folder a tab shows is deleted, renamed elsewhere or goes with its drive, the tab moves to the nearest
  folder above it that still exists, or to This PC, and Back returns to it.
- After a restart for an update, Windows starts rexplorer again with its tabs, when Windows is set to restart apps.
- Folder options has "Open Win+E in a new window" (off by default).
- After Send to > Compressed (zipped) folder, the new zip is selected and its name is ready to edit.
- The sidebar has a scroll bar when its rows do not fit.
- For screen readers: tabs, crumbs, toolbar buttons, sidebar rows, Home tiles and palette results say where they stand
  ("3 of 12"), and each palette result is its own item.

**Fixes.**
- Once rexplorer was the default file manager, a program's "Show in folder" opened the folder with nothing selected,
  and the program hung for over 15 seconds. Now the file is selected and the program goes on at once (in 1.0.0 too).
- Opening Control Panel ended rexplorer (in 1.0.0 too).
- A copy that Windows still runs for rexplorer when the last window closes now finishes: the process stays until the
  copy ends, at most a minute after its last dialog.
- A drop while the list reloaded, sorted or filtered went into the folder that had that row before, not the one under
  the pointer (in 1.0.0 too).
- `master-install.ps1` never returned after making rexplorer the default file manager, and `install.ps1` waited the
  same way after an update. `rexplorer --import-explorer --quiet` showed a window, so `install.ps1 -Quiet
  -ImportExplorer` waited forever on an unattended machine (both in 1.0.0 too).
- A language file named with a region, such as `pt_BR.ini`, fell back to English (in 1.0.0 too).
- The sidebar could wait 30 seconds or more behind other programs at start; it fills in within about two seconds.
- A bookmark to a share that does not answer emptied the sidebar for 42 seconds; such a bookmark, one to a folder that
  is gone or one to a file now keeps its row.
- In a narrow window or at a large text size the command bar cut off More and other buttons; it now drops their
  labels.
- A `settings.ini` that cannot be read as settings starts rexplorer with the defaults and a message, and the file is
  kept as it was, with a copy in `settings.ini.bad`.
- More than 32 chosen Details columns survive a restart. A row's info tip no longer shows the previous folder's tip.
  The command palette no longer highlights the result under a pointer that has not moved.

**Security.**
- Text that names a link, such as `scheme:...`, could start the program registered for it, whether typed in the
  address bar, given on the command line or kept in a saved tab (in 1.0.0 too). It is refused now: rexplorer opens
  only what Windows calls a folder. From the command line an `http:`, `https:`, `mailto:` or `ms-settings:` link or a
  `shell:AppsFolder` app opens only when it is the only argument. A name typed in the address bar that Windows would
  read as another file (a trailing dot or space, a stream, a short 8.3 name) is judged as the file Windows opens.
- In the address bar, a relative name of a file that runs code is refused, and an elevated window does not take
  programs from your own App Paths.
- Making rexplorer the default file manager, or removing it, could replace or delete the setting of another file
  manager whose name contains "rexplorer", such as Better Explorer (in 1.0.0 too).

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

**Reporting problems.** Open an issue at https://github.com/CodingDiego/rexplorer/issues with the steps, what you
expected and what happened, your Windows version, and `rexplorer.log` from `%APPDATA%\rexplorer` if it has lines
from that time (it holds no file paths). After a crash, `%LOCALAPPDATA%\rexplorer\crashes` holds a `.dmp` and a `.txt`; attach them only
if you are comfortable sharing them (`SECURITY.md` says what they contain). Report security problems privately, as
`SECURITY.md` describes.

**Roadmap.** `VERSION-1-X.md` lists what the 1.x line still needs; each item has an issue (#71).

The binary is built by GitHub Actions from the tagged commit, twice, and the job fails if the two builds differ.
