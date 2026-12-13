# Contributing

Thanks for helping. Bug reports, ideas and pull requests are all welcome.

## Before you start

- For a bug, open an issue with the bug template. Include your OS, the app
  version (shown at the bottom of the sidebar) and the steps to reproduce.
- For a larger change, open an issue first so we can agree on the approach.

## Set up

See [Requirements](README.md#requirements) and [Installation](README.md#installation)
in the README. Then:

```sh
npm ci
npm run tauri dev
```

## Checks to run before a pull request

```sh
cargo test --workspace
npm test
npm run check
```

CI runs the same checks on Windows, macOS and Linux.

## Guidelines

- Keep the scanner read-only. It must never follow symlinks or junctions and
  never download cloud placeholder files.
- Anything that deletes files goes to the system trash, never a permanent delete.
- Add a test for every bug fix and every new rule or detector.
- Pin new dependencies to an exact version, prefer permissive licenses
  (MIT, Apache-2.0, BSD), and add them to [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
  Copy the license text into [licenses/](licenses/) when its license asks for it.
- Don't copy code from elsewhere without naming the source and license in a
  comment and in THIRD-PARTY-NOTICES.md.
- Use placeholder paths and names in tests and examples, never real ones.
- Change the version with `npm run version:set -- x.y.z`; it updates every manifest.

By contributing you agree that your contribution is licensed under the
[MIT License](LICENSE).
