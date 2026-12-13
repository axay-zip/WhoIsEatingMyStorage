# Security policy

## Supported versions

Only the latest release gets security fixes.

## Reporting a problem

Please don't open a public issue for a security problem. Use GitHub's private
reporting instead: on the repository's **Security** tab, choose
**Report a vulnerability**.

Include what you found, the steps to reproduce it, and the version and OS.
You'll get a reply as soon as possible.

## What counts

This app reads your disk with your own rights (or administrator rights for the
fast NTFS scan) and moves files to the trash only when you confirm. Problems
worth reporting include anything that could make it:

- delete, move or change files you didn't confirm,
- follow a link or junction out of the folder being scanned,
- send data off your computer (the app makes no network requests), or
- run code from a scanned file.
