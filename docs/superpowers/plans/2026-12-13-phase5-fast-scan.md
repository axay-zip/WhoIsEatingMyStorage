# Phase 5 — Fast scanning (NTFS file table) and correct Windows hardlinks

> Execute inline with superpowers:executing-plans. Logic is test-first.

**Goal:** Scan whole NTFS drives in seconds instead of minutes by reading the NTFS file table ($MFT) directly, and count hardlinked files once on Windows.

**Spec:** design doc Phase 5 row ("Fast scan backends (NTFS MFT, getattrlistbulk), Windows hardlink dedupe").

**Scope ruling:** the macOS `getattrlistbulk` backend is deferred: it cannot be tested on this machine, and shipping an untested scanner risks wrong numbers. The current macOS scanner stays. Linux keeps the parallel walker.

## How the NTFS scanner works
- Used only when all hold: Windows, running as administrator, scan root is the root of an NTFS volume (e.g. `C:\`). Otherwise, or on any error, the normal parallel walker runs (automatic fallback).
- Open the volume (`\\.\C:`), ask for its geometry (`FSCTL_GET_NTFS_VOLUME_DATA`), read MFT record 0 to get the $MFT's own extents (run list), then read the whole table in large sequential chunks.
- Each 1 KiB record: check the `FILE` signature, apply the update-sequence fix-ups, skip records not in use. Parse attributes:
  - `$STANDARD_INFORMATION` (0x10): last-modified time, file attributes (reparse point, recall-on-access = cloud placeholder).
  - `$FILE_NAME` (0x30): parent record + name. DOS-only (8.3) names are skipped; every other name is one link.
  - `$DATA` (0x80, unnamed only): size. Resident → logical = value length, allocated = 0 (stored inside the MFT record). Non-resident (first extent only) → logical = data size, allocated = allocated size, or compressed size for compressed/sparse files.
  - `$REPARSE_POINT` (0xC0): tag. Name-surrogate tags (symlinks, junctions, mount points) become symlinks (not descended); other tags (cloud files) are placeholders.
  - Extension records (base reference ≠ 0) add their attributes to the base record.
- System metafiles (records 0–23 and `$Extend`) are left out, so Ghost Space keeps reporting the NTFS table separately.
- The tree is built from the root directory (record 5). A file with several links appears under each parent; the first counts its size, the others are flagged `HARDLINK_DUP` with size 0. Unreachable (orphan) records are ignored.
- Folders the walker could not read (denied) are included, because the volume is read directly.

## Tasks
1. `scanner::ntfs::parse` (pure, all OSes): fix-ups, attribute walk, run list decoding, FILETIME → Unix, record → `MftRecord`; tests with hand-built records.
2. `scanner::ntfs` tree building from records: links, hardlink dedupe, reparse, metafiles, orphans; tests.
3. Windows reader (`scan_ntfs`) + `ScanMethod` on the tree + automatic choice in `scan_auto`, with fallback. Example `ntfs_compare` prints walker vs MFT totals and timings.
4. App: use `scan_auto`; show "Fast NTFS scan" in Explore; Ghost Space drops the "denied folders" and "WinSxS hardlinks" notes for MFT scans; Drives page suggests running as admin on Windows for a fast scan.
5. Verify on C: as administrator (user approves the UAC prompt): totals close to the walker's plus previously denied folders, Windows folder smaller (hardlinks), much faster. Docs, version 0.5.0, merge.
