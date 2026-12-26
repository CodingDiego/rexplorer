# Security policy

rexplorer replaces Windows Explorer's folder windows, so it opens whatever is on your disks, USB sticks, archives
and network shares. Bugs that let such content run code, write outside where it should, leak credentials or
crash the window are security issues, and reports are welcome.

## Supported versions

Only the latest commit on `master` is supported. There are no release branches yet; fixes land on `master`.

## Reporting a vulnerability

Please report privately, not in a public issue:

- Use GitHub's **Report a vulnerability** button on the repository's
  [Security tab](https://github.com/CodingDiego/rexplorer/security/advisories/new).

Include the Windows version, the rexplorer commit, the steps or a sample file that triggers it, and what happens.
A minimal crafted file (archive, shortcut, folder name) is the most useful thing you can attach.

You can expect an acknowledgement within 7 days and a fix or a plan within 30 days for confirmed issues. Credit
goes in the fix's commit message and the advisory unless you prefer otherwise.

## Scope

In scope:

- Content-driven issues: archives, file and folder names, shortcuts, previews, thumbnails, network locations.
- The installer and uninstaller (`--install`, `--uninstall`, `--register`, `--unregister`, `scripts/install.ps1`,
  `scripts/master-install.ps1`, `scripts/restore-explorer.ps1`) changing or removing
  registry keys or files they did not create.
- Credentials (for example FTP passwords) shown on screen or written to disk.
- Anything that makes rexplorer run with more rights than the user who started it.

Out of scope:

- Changes made by code already running as the same user (it can edit HKCU and `%APPDATA%` directly anyway).
- Vulnerabilities in Windows itself, shell extensions or preview handlers from other vendors (report those to
  their vendors), unless rexplorer makes them reachable where Windows Explorer would not.
- RAR library bugs: report them to [RARLAB](https://www.rarlab.com/); tell us too so the bundled version can be
  updated.

## How rexplorer limits exposure

- Archive entries that would extract outside the destination (`..`), that the RAR library would write under
  another name than the one listed, or whose name holds a control character are skipped. Each extracted file gets
  the archive's Mark-of-the-Web as soon as it is written; an archive on a share in the Internet zone marks its
  files too.
- Thumbnails of pictures inside an archive extract at most 32 MB per picture and 256 MB per folder view, and none
  from a solid archive (each picture would unpack everything before it).
- A password in an `ftp://` address is removed before the address is shown or saved: the address bar, tabs, the
  window title, the palette, error messages, the session file and the crash state get it without the password.
- SFTP (`core/sftp.rs`): ssh.exe is Windows' own, by its absolute path under the system folder, and checks the
  server's host key on every connection against `%APPDATA%\rexplorer\known_hosts` (first) and the user's own;
  rexplorer passes `StrictHostKeyChecking=ask` and nothing weaker, so a new key is asked about with its SHA-256
  fingerprint and a changed one is refused with no way to accept it. The host goes after `--`, the user and port as
  `-l`/`-p` values, and an address whose host starts with `-` or holds anything but letters, digits, `.`, `-`, `_` (or
  an IPv6 address in brackets) never reaches ssh. The user name passes rexplorer's own allow-list (letters, digits,
  `.`, `_`, `-` not first, `@`, `\` not last), so no shell character reaches a `%r` in the user's ssh config. Passwords and passphrases are asked by rexplorer.exe itself in its
  askpass mode (selected only by the ssh child's environment), written to ssh's pipe and zeroed; they are never on a
  command line, in the environment, a file, the log or an address (an `sftp://user:password@` address is refused).
  Server replies are bounded (256 KiB a packet, 100,000 rows a folder, 64 folders deep) before anything is
  allocated, at most one reply waits to be read (a packet nobody asked for ends the session, nothing piles up), a
  reply to no request ends the session, and a listed name is kept only if Windows can hold it as one
  path step (the archive rule, plus `/`, `\` and the characters Windows refuses). Links are never followed by a
  recursive copy or delete. What is fetched to open, preview or copy goes to a folder made for that run, under a
  name that cannot be made ahead of it and for this user and the system alone (`item::private_dir`), and is removed
  on exit. Every write and every reply times out (60 s). Each session's ssh.exe is started
  suspended, put in a job of its own that ends with rexplorer (even after a crash), and only then run, so the askpass
  prompt and any ProxyCommand it starts end with the session too; if it cannot join the job it is ended and nothing
  connects. Closing the window ends transfers and sessions within seconds. Downloaded copies, a folder's files
  included, carry Mark-of-the-Web.
- Send via Bluetooth (`core/bluetooth.rs`, `core/obex.rs`) sends the selected files, their names without their folder
  and their sizes to the one paired device picked, and nothing else. It connects only after that pick, never searches
  for devices and never makes this PC visible. The link must be authenticated and encrypted with the pairing's key, or
  nothing is sent: a device that only claims the paired one's address gets no file. The device's responses are bounded
  (8 KiB each, checked before anything is allocated) and time out (120 s). Device names and addresses are shown in its
  windows and written nowhere.
- Every file in `%APPDATA%\rexplorer` is replaced whole (written beside it, then renamed), so a crash or two windows
  writing at once never leave half a file.
- Preview handlers run out of process (`prevhost.exe`) and are not used for files from the Internet zone.
- An elevated start restarts unelevated unless `--elevated` is passed. It needs the desktop shell's token and that
  user's environment from Windows; when either cannot be had, the window stays elevated.
- Everything rexplorer installs is per-user (HKCU, `%LOCALAPPDATA%`); nothing needs administrator rights.
- Where the desktop runs with fewer rights, an install joins it instead of running above it, so it cannot be made
  to follow a link that another of your programs put in your own folders with an administrator's rights. Started as
  administrator on a PC with User Account Control on, `--install`, `--uninstall`, `--register`, `--unregister`,
  `--import-explorer` and the setup window run again under the desktop's own token; the elevated process reads none
  of your settings, themes or language files first, only waits, and passes on the exit code. For what it starts it
  asks Windows for the signed-in user's environment (Windows reads that user's `HKCU\Environment` and `Volatile
  Environment` for this, inside the elevated process; the values go into the new process's environment and nowhere
  else), with the `REXPLORER_*` test overrides and, for the same account, `APPDATA` and `LOCALAPPDATA` of the elevated
  one; nothing else set in an administrator's terminal reaches it.
  With no such token to join (no desktop shell, one that is elevated too, one that cannot be opened) it changes
  nothing and exits with 1; `--elevated` does not change this, and a window kept elevated refuses Install, Uninstall
  and the default file manager entries of its Settings menu. It needs Windows' Secondary Logon service; where that is
  disabled an elevated install exits with 1.
  After an administrator's password typed for a standard user the hand-over is attempted and not verified. If the
  signed-in user's desktop shell can be opened, the install runs with their token and lands in their profile.
  Opening another account's process may need a privilege rexplorer does not turn on; then the result is the refusal
  above (an administrator with User Account Control on) or an install in place (next).
  Not covered: started with an elevated token that has no filtered half (User Account Control off, the built-in
  Administrator, SYSTEM; a remote or service sign-in may be one, not checked) and with no desktop shell it can join,
  it installs in place as it did before, whoever is signed in, and honours that process's own `REXPLORER_INSTALL_DIR`,
  `REXPLORER_REG_BASE` and `LOCALAPPDATA`. With User Account Control off nothing of the account runs with fewer
  rights. Programs with fewer rights can exist there when the same account runs them in another session, or when a
  standard user is signed in and their shell was ended, is a custom one or cannot be opened. Outside these cases the
  test overrides (CONTRIBUTING.md) are read by an install only with the rights of whoever set them.
- A token rexplorer cannot read counts as elevated, and such a process starts no copy of itself.
- A window kept elevated (`--elevated`) leaves the clean-up of old copies in the install folder to the next window
  that is not.
- Dependencies are checked with `cargo audit` in CI every week; failures are triaged within 7 days (see
  CONTRIBUTING.md, Dependencies).
- Releases are built by GitHub Actions with every action pinned to a commit. The run stops at its first step for a
  tag whose commit is not on `master`; that step is part of the tagged commit's own workflow file, so it guards
  against a mistake, not against someone who can push tags. No job that can sign or write runs anything the repository built: the job that builds cannot write to
  the repository; a second attests where the files came from (`gh attestation verify <zip> --repo
  CodingDiego/rexplorer`) and saves that attestation, `rexplorer-<version>.sigstore.json`; a third, which can write
  nothing, runs the verifier built from the same tag, which must accept both exes with it (for a pre-release tag: must
  refuse the x64 exe at its identity, which shows a real run gets that far); only then does a fourth
  publish the files and that same attestation.
- `rexplorer.exe` loads the Windows DLLs it imports from System32 only, so a DLL planted beside a downloaded
  `rexplorer-setup-*.exe` (in Downloads, say) is not loaded.
- No telemetry: crash reports stay on your PC (next section).
- The update check is off by default (the Settings button's menu, Folder options > General, or the question a new
  `--install` asks, unchecked). When on, each rexplorer window that starts makes one HTTPS GET to `api.github.com` for the latest release unless
  one was made in the last day (two windows started in the same instant can each make one), follows no redirects,
  reads at most 1 MiB within 30 seconds and sends nothing beyond the request itself (`User-Agent:
  rexplorer/<version>`; no cookies, no credentials, no ids). With the setting off the daily check makes no request and
  writes no file. "Check for updates" in the Settings button's menu makes that same single request once, at the
  click, whatever the setting says, notes the answer in `update-check.txt`, and does not turn the daily check on.
- Only a click in the installed copy (the update notice's "Update now", the Settings menu's entry for a found
  version, or "Download and install" and "Try again" in the Updates window), answered Yes in the question each of
  them asks (No by default), downloads anything, and only for a version newer than both the running and the installed copy:
  `SHA256SUMS.txt` (at most 64 KiB), this build's bare exe (at most 64 MiB) and `rexplorer-<version>.sigstore.json`
  (at most 256 KiB) from that release on `github.com`. One redirect is followed, over HTTPS on port 443, to
  `github.com` or a host under `githubusercontent.com`, nowhere else. An elevated window offers only the release page, and
  where the desktop runs with fewer rights opens it in a browser started with those (or shows its address when it
  cannot). With User Account Control off everything runs elevated, the browser too.
- The exe is installed only if two checks both pass. It is listed once in `SHA256SUMS.txt` with a matching SHA-256
  and is an exe for this PC's architecture. And the Sigstore bundle proves, without any request and without trusting
  this PC's clock, that `.github/workflows/release.yml` of this repository (by its name and its numeric id) built
  exactly these bytes under this file name at the tag `v<version>` on a GitHub-hosted runner, and that the signature
  was entered in Sigstore's public log (Rekor) while its ten-minute certificate was valid. The app pins Sigstore's
  intermediate CA certificate and Rekor's public key for this and verifies with Windows' own crypto. There is no
  override and no fallback to the hash alone: a release without the bundle, or with one that does not verify,
  installs nothing. The exe then runs as `--install --quiet` from a new folder inside the per-user install folder (not
  `%TEMP%`, which can be shared), and refuses there unless it is itself newer than the installed copy, is that
  very copy byte for byte (another window's update got there first), or finds no installed copy recorded.
- What this does not prove: who pushed the tag. Whoever can push a `v*` tag (the owner's
  GitHub login, or a stolen one) can publish a release that Update now installs; the build and its log entry are
  public, but nothing stops it. Replacing the files of a published release, or offering an older release as a newer
  one, no longer works. The files are still not code-signed.
- The app does not check the certificate-transparency timestamp inside the signing certificate. That matters only to
  someone who holds Sigstore's CA key and wants a certificate for this workflow that appears in no certificate log;
  their signature would still have to be in Rekor, which is public.
- The pinned keys are Sigstore's, and the app reads one bundle format and one log (Rekor v1). When Sigstore replaces
  a key (the intermediate expires 2031-10-05), or GitHub's attestations move to Rekor v2, every installed copy
  refuses every later update: "Update now" reports that it could not verify the release, and the fix is one manual
  download of a newer `rexplorer-setup-*.exe` from the releases page. To spare users that, a release that accepts
  both the old and the new form has to be published while the old one still signs, so that installed copies can
  still take it; after the switch it is too late.

## Known limitations (after the 2026-11-14 review)

- **The list view's own notifications.** No message rexplorer's own code sends or posts carries a pointer or a
  handle that it trusts from the sender any more: worker results (thumbnails and Home icons included) wait in the
  window's own queue and their message carries nothing, and the accessibility request (`WM_ACC_ITEMS`) and the custom
  controls' notifications (`WM_NOTIFY` with rexplorer's own structures) are read only when rexplorer itself sent that
  message, with that pointer, to that window on that thread. Two messages from the system are read through their pointer. The shell's drag image request
  (`ShellGetDragImage`) is answered by Home once per drag, only from Home's own thread and only during the call
  that starts a drag from Home; at any other time, or a second time, it is ignored. And what every Win32 program
  has: the notifications the system's list view sends the main window (`WM_NOTIFY` from comctl32) are read through
  their pointer, so another program running in the same
  session, as the same user and at the same or a higher integrity level, can crash rexplorer with a forged one.
  Windows blocks such messages from lower-integrity programs, and a program at the same level could already inject
  code: a robustness gap, not a privilege boundary.
- **Undo's identity check leaves a short window.** Before an undo moves, renames or recycles something, rexplorer
  checks that the item is still the one it recorded (its file id, or for a paste or drop a free name of the shell's
  form with the source's size and time), and checks the file id again when the shell is about to act on each item
  (the shell's Pre callbacks); a move or rename back also requires the old name still free there, so the shell's
  Replace or Skip dialog, during which a swap would go unseen, is never reached. What remains is the moment between
  the shell's Pre callback and its own move, rename or delete, and the Recycle Bin confirmation: with "Display delete
  confirmation" turned on, whether the shell shows it before or after its Pre callback was not checked (the test
  machine has it off, and turning it on is a Windows setting the tests must not change). The shell's own operations
  still apply (a delete goes to the Recycle Bin, where it can be restored), and only files the user can already
  change are reachable.
- **The desktop helper trusts the shell's process.** It acts only on a desktop list owned by the process of the
  shell's desktop window (`GetShellWindow`). A program that can run code inside explorer.exe is beyond this check,
  as it is beyond any other.
- **Work that still runs on the window's thread can freeze the window.** None of these writes or exposes anything;
  the window stops answering until the work ends. Dragging a large file out of a `.rar` extracts it before the drag
  starts. Details columns the shell computes slowly (Length or Title on a network share, overlay icons from another
  program) are read as rows are drawn. Ctrl+Z after a delete searches the Recycle Bin, which is slow with tens of
  thousands of items in it.
- **A change made while a folder loads can be missed.** The folder is watched from the moment its list is shown, so
  a file renamed during a long load keeps its old name until the next change or F5.
- **An archive job outlives the window.** Closing the window during an extraction leaves rexplorer running without
  a window until the extraction ends, so that it is not cut short. An archive that never finishes keeps that process
  until it is ended in Task Manager.

## Sending a crash report

Nothing is uploaded automatically, ever. A crash leaves its files in `%LOCALAPPDATA%\rexplorer\crashes` (the temp
folder if that variable is not set):

- `rexplorer-<time>-<pid>.dmp`, a minidump, for every crash.
- `rexplorer-<time>-<pid>.txt`, a short text report. A panic writes it at once, with the message and a backtrace. A
  native crash (an access violation, for example) writes a small `.seh` record at the moment of the crash, and the
  next start, usually the automatic `--recover` one, turns it into the `.txt`: the version, the exception code and
  its name, the address, the module and offset when known, the thread and the UTC time.

The newest 10 dumps are kept; each one's `.txt` goes with it. While rexplorer runs, one empty `.seh` file sits in
that folder; that is normal, a clean exit removes it, and one left by a run that was killed is removed at the next
start. A crash in the last moments of exit, after that file is removed, leaves its minidump without the text record.
After a crash the recovered window offers to open the folder.

To report a crash, attach the `.txt` and the matching `.dmp` to a GitHub issue, or, if you would rather not make
them public, to a private advisory (the **Report a vulnerability** button above). Say what you were doing and which
version you ran. A dump holds part of the process memory, which can include names and paths of files you had open:
look before you share it, and send only the `.txt` if you prefer.

## Security reviews of the 1.0 candidate line

- **2026-10-10:** the whole project was reviewed; every finding was fixed.
- **2026-11-10** (pull request #81, Explorer parity, accessibility, Spanish, the desktop icons view): a security
  review of the whole diff in each round of work; the findings were fixed in that pull request.
- **2026-11-10 to 2026-11-12** (pull request #82, released as 0.2.0): four security review passes over the whole
  diff (it holds the new install model and take-over journal, the restore script, archive passwords and drag-out and
  the update check). Every finding of medium severity or higher was fixed before the merge: archive overwrite through
  renamed entries, archive link members (symbolic links and junctions), the smoke test's drag guard, and the order of
  the crash-recovery steps. Also fixed then: names in the long-path rename, and the jump list under the test install
  overrides.
- **2026-11-13** (the v1 remaining-work round, released as 1.0.0-rc.1 and rc.2: undo of pastes and drops,
  multi-volume .rar, native crash reports, tab hand-off between windows, right-to-left layout, fuzzing). Hardening
  in the round: undo of a copied folder checks the folder's file id, the tab hand-off message carries no pointer, the
  Home drag image is not built inside a cross-thread call, a crash record of the wrong size is deleted unread, worker
  results carry no pointer, and undo checks each item's file id again when the shell acts on it. A review at the
  rc.2 tag then gave the desktop helper's low-level hooks (`--desktop`) and the install their explicit pass
  ([#60](https://github.com/CodingDiego/rexplorer/issues/60)) and found, all fixed after rc.2:
  - medium: the helper decided "this is the desktop" from window class names alone, so a program's look-alike list
    could make it build the menu for, and act on, the real desktop's icons at the look-alike's indices; and its
    selection reads had no timeout, so a list that never answered froze the helper while its hooks kept taking every
    desktop right-click. It now requires the list to belong to the shell's process and reads its selection first,
    with a one-second timeout (no menu on a timeout), and drops a click it could not get to within 2 seconds. The
    calls into Explorer after that first answer (finding the desktop's view, building and running the menu) still
    have no timeout, so an Explorer that hangs between the read and those calls can still hold the helper.
  - low: the helper's Delete compared only the number of selected icons with its menu's; `--register` registered the
    exe it ran from (from a folder other accounts can write to, one of them could replace the exe that then runs at
    sign-in); a right-drag released while the press was being handed back could leave the right button down; a menu
    key whose release the helper missed was swallowed once in any window; uninstall deleted any file, and any
    registry value or empty key, its records named; `install.ps1` in a release folder fell back to building; `restore-explorer.ps1 -RestartShell` started
    `explorer.exe` by bare name (App Paths may still name rexplorer); the jump list quoted a drive root as `C:"`.
  - a further read of the search syntax, settings and session files found one more: a tab name with a line break
    (from an FTP server) could add lines to the session file, such as a `tab=` that opens a network path at the next
    start. Fixed.
  - the leftovers of [#84](https://github.com/CodingDiego/rexplorer/issues/84): the accessibility request, the custom
    controls' notifications and the bitmap results trusted a pointer or handle from the sender (now ours only, or
    queued); with a conflict dialog on screen the undo re-check missed a swap made while the dialog waited (a test
    showed it; undo now never reaches that dialog); items the shell cancelled after a refused one lost their undo
    entry; the thumbnail worker's apartment did not pump between requests.
- **2026-11-14** (the audit before 1.0.0: five read-throughs of the whole program, one each for archives and
  content, the profile and credentials, launch and install, window messages, and reliability, then a live round on
  Windows 11). Found and fixed:
  - high: a `.rar` member named like a network path (`//server/share/x`) passed the "stays inside the destination"
    check, and the RAR library then wrote it as `x` in the destination, over a file already there. Members the
    library would write under another name are now skipped, as are names with control characters.
  - medium: when an extraction failed part way, the files already written had no Mark-of-the-Web; an archive opened
    from a share in the Internet zone gave its files no mark, and such a file could reach a preview handler; an
    `ftp://` password showed in the palette's rows, the window and tab titles and the name handed to Windows
    Explorer; a read error on `settings.ini` made the next setting saved replace the whole file; a folder name with
    `;` started a second command in Windows Terminal ("Open in Terminal"), and `wt.exe` was looked up along `PATH`;
    `--uninstall` removed the program without asking, and its record (a file the user can edit) could name any
    empty folder for removal, in `restore-explorer.ps1` too; a tab that crashed rexplorer while loading was opened
    again by the automatic recovery start.
  - low: a theme's `icon_theme` could be a path; `font_size` had no limits; a recent place, a command-line folder
    or a name passed to Explorer could carry a line break or a quote into the next program's arguments; profile
    files were written in place; the restart of an elevated start searched for its exe by the command line's first
    word, and `--desktop-icons` stayed elevated when that restart failed; `uxtheme.dll` was loaded by bare name; a
    private message was accepted by its pointer alone, whichever window or message id it came with; a dropped file
    list from another program was read through the shell's helper with no bound on count; a context menu's default
    command id was used unchecked; the release workflow used actions by tag and built with a token that could write.
    A last review of the whole change found one more: after an Explorer switch such as `/select,`, later `-` options
    still counted, so a program that starts `explorer.exe /select,<path>` without quotes could be made to pass
    `--uninstall --quiet` by a file named that way. They are paths now, as they already were after a path.
  - reliability: a list cell or icon was worked out through a borrow of the listing while a shell call pumped
    messages (a reload during it left a dangling row); a rename or delete in search results could act on the row
    index after the rows had moved; a second context menu could open while the first one's command still ran;
    opening a context menu read the destination folder even with nothing to paste (a hang on a slow share);
    sign-out lost the session and window placement; the helper processes left no trace of a panic; a thumbnail kept
    showing a picture's old content after the file changed; closing the window cut an extraction short.
  - from the live round: with rexplorer registered, Win+E opened Windows Explorer on Windows 11 build 26300 (the
    shell ignores the per-user override there), so the desktop helper takes Win+E itself; a shortcut's arrow was
    drawn at the wrong size after the display scale changed.
  The limitations above are what remains.

## Security reviews since 1.0.0

- **2026-12-16** (pull request #102: search inside files, renaming several items, network devices, sidebar menus):
  a security review of the whole diff found one medium and four low points, all fixed in that pull request: links
  are no longer followed when file contents are read, device names are refused in a batch rename, folders that
  differ only in case are kept apart, a dead network folder in the sidebar no longer holds the window, and machine
  details went out of the docs.
- **2026-12-17** (pull request #103: the remaining gaps against Windows Explorer): a review of the diff found one
  medium point (a relative name without an extension could start a program beside it) and one low one (a bookmark
  naming a link, opened in a new window); both were fixed there. The same pull request stops text that names a link
  (`scheme:...`) from starting the program registered for it, whether typed in the address bar, given on the command
  line or kept in a saved tab; 1.0.0 had that fault. Kept, from the command line only and only as the single
  argument: an `http:`, `https:`, `mailto:` or `ms-settings:` link and a `shell:AppsFolder` app.
- **2026-12-18** (pull requests #113 and #120): a review of both diffs. #113 passed; #120 passed with fixes, all
  applied: the smoke check that looks up a host that does not exist runs only on CI, and the accessibility annotation
  server checks its pointers, writes its out-parameter without dropping it and is disconnected when its window goes.
  #120 also stops registration from taking another file manager's folder command for its own when its path contains
  "rexplorer" (#105; 1.0.0 had that fault).

These three rounds were released together as 1.1.0.
