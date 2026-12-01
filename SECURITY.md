# Security policy

## Supported versions

Security fixes go into the latest release only.

## Report a vulnerability

To report a vulnerability, don't open a public issue. Instead, follow these
steps:

1. Go to the repository's [**Security**](https://github.com/Osaidk/MergeWatch/security)
   tab.
2. Select **Report a vulnerability**.
3. Describe the problem, how to reproduce it, and what an attacker could do
   with it.

If you can't use that form, email osaid.mazin@gmail.com instead.

You get a reply within a week. After a fix is ready, the report is published
as a security advisory, with credit to you unless you'd rather stay anonymous.

## How Mergewatch handles your token

- **GitHub CLI:** The app reads the token from `gh auth token` and keeps it in
  memory only, for up to 30 minutes.
- **Personal access token:** The app stores it in Windows Credential Manager,
  the macOS Keychain, or the Linux Secret Service, never in a file.
- **The window:** The token never reaches the app's window. The window's
  GitHub requests go through the app's engine, which allows only reads.
- **Links:** The app opens only `https` links on the GitHub host you set.
