rexplorer 1.6.1 follows 1.6.0. It restores drag selection beside file names and adds drag selection on Home.

- Drag from the blank space beside a file name to select files in Details, List, and Small icons. Hold the
  pointer past the edge to keep selecting as the list scrolls.
- Drag to select tiles and recent files on Home. Ctrl toggles the items the box crosses, Shift adds to
  the selection, and holding the pointer past the edge scrolls the page.
- To move files, drag from a file name, an icon, or an already selected file.

**Download.** Choose the x64 or ARM64 setup executable for your PC. Portable ZIPs and standalone executables are
also available. Setup executables are unsigned, so Windows SmartScreen may warn. SHA256SUMS.txt lists file
checksums. The Sigstore bundle is used by rexplorer's built-in update verification.

**Update.** If you already have rexplorer installed, open Settings > Update now and choose Download and install.
An upgrade keeps your update preference. See the
[installation guide](https://github.com/CodingDiego/rexplorer/blob/master/docs/USER-GUIDE.md#install)
for setup options.

**Known gaps.** Hosted Windows mouse tests cover Details, List, edge scrolling, and moving files by dragging.
Home was tested with simulated input. Small icons and Ctrl or Shift drag in the file list have no real-mouse
coverage. Right-button box selection is unavailable. See the
[Explorer parity checklist](https://github.com/CodingDiego/rexplorer/blob/master/docs/EXPLORER-PARITY.md)
and the 1.6.0 entry for other known gaps.

[Full changelog](https://github.com/CodingDiego/rexplorer/blob/master/CHANGELOG.md#161---2026-12-31)
