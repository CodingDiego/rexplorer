Machine: 12th Gen Intel(R) Core(TM) i5-12450H, 12 logical cores, 32 GB RAM, Windows 10.0.26300; Explorer 10.0.26100.6713 (WinBuild.160101.0800); rexplorer.exe built 2026-12-21 19:36 (5337 KB); run 2026-12-21, 7 runs per cell after 1 warm-up, median (min-max).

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
| Private working set after opening 100,000 files (MB) | 23.9 (23.6-24.6) | 122.8 (122.2-123.3) | 0.19x |
| Private working set after opening 20,000 files (MB) | 10.6 (10.5-11.1) | 103.7 (103.5-104.7) | 0.10x |

Explorer windows hosted by a new explorer.exe process (memory = that whole process): 35 of 35 measured opens; the rest are the growth of an existing process.

Folder times end at the full item count in the rexplorer list or the Explorer status bar. Explorer can draw rows before the count arrives. First paint uses a pixel threshold and is approximate.

| Files | Explorer first rows (ms) | Complete counts measured (rexplorer / Explorer) |
|---:|---:|---:|
| 200 | 920 (898-1,034) | 7 / 7 |
| 1,000 | 925 (898-945) | 7 / 7 |
| 10,000 | 945 (912-978) | 7 / 7 |
| 20,000 | 974 (959-987) | 7 / 7 |
| 100,000 | 1,244 (1,138-1,334) | 7 / 7 |
