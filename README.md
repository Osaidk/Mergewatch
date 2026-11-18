# Mergewatch Tauri

Mergewatch Tauri is a port of [Mergewatch](../pr-dashboard) from Electron to
[Tauri](https://tauri.app/). It shows your open GitHub pull requests in one
window and notifies you when someone comments, requests changes, approves, or
merges. It has the same features and the same window as the Electron app, in a
much smaller package.

## Side panel

The column next to the PR list scrolls, and each section collapses when you
select its heading:

- **Activity:** Comments, reviews, and merges on your PRs. **Clear** empties the
  list and removes Mergewatch's notifications from the notification center.
- **Latest commits:** The newest commit on each PR in the selected tab, such as
  **All** or **Your turn**, with its message, author, branch names, and short
  commit ID. Select a commit to open it on GitHub.
- **Merged:** Your PRs merged in the last 24 hours, grouped by repository. To keep
  them for up to 7 days, change **Keep merged** in **Settings**. The app also
  searches for merges every 15 minutes, so merges that happened while it was
  closed still appear.

Each section shows 8 entries at first. Select **Show all** to see the rest.

## How it differs from the Electron app

- **Engine in Rust:** Polling, change detection, notifications, the tray,
  snooze, quiet hours, settings, the request counter, and the PR actions run
  in Rust, in the app's main process. They keep running in the tray after the
  window closes, with no web view.
- **Same window:** The window's HTML, CSS, and JavaScript come from the
  Electron app. `src/bridge.js` gives them the same `window.api` the Electron
  preload script did, backed by Tauri commands and events.
- **Analytics in the window:** Analytics are computed in the window, because
  they're needed only while it's open. Their GitHub requests go through Rust,
  so the token never reaches the window, every request is counted, and only
  reads are allowed.
- **System web view:** Tauri uses the web view already on the computer:
  WebView2 on Windows, WebKit on macOS, and WebKitGTK on Linux. The installer
  doesn't carry a browser.
- **Token storage:** A personal access token is kept in Windows Credential
  Manager, the macOS Keychain, or the Linux Secret Service.
- **Separate app:** The app ID is `dev.mergewatch.tauri` and the product name is
  **Mergewatch Tauri**, so it installs and runs next to the Electron app. Its
  data is in `%APPDATA%\dev.mergewatch.tauri` on Windows.

## Size and memory

Measured on Windows 11 on 2026-11-18, with the same account and PRs. Memory is
the private working set, which Task Manager shows, for the app and all its
processes, including the web view's.

| What | Electron | Tauri |
|---|---|---|
| Installer | 115.8 MB | 1.8 MB |
| Installed app | 357 MB | 4.7 MB |
| Window open | 123 MB | 111–138 MB |
| In the tray | 98 MB | 6 MB |
| Started hidden at sign-in | 56 MB | 3 MB |

With the window open, both apps run a Chromium web view, so memory is about the
same. With the window closed, Tauri shuts the web view down and only the Rust
engine keeps running.

WebView2 normally downloads Edge components into the app's data folder, such as
a video DRM module, ad-filter lists, and speech recognition, about 57 MB in all.
Mergewatch uses none of them, so it starts WebView2 with `--disable-component-update`.
Its web view folder holds about 10 MB of caches instead of about 70 MB.

## Requirements

- [Node.js](https://nodejs.org/) 20 or later.
- [Rust](https://www.rust-lang.org/tools/install), stable.
- On Windows, the Microsoft C++ build tools, which come with Visual Studio's
  **Desktop development with C++** workload, and the WebView2 runtime, which
  Windows 11 includes.
- On Linux, the packages in Tauri's
  [prerequisites](https://tauri.app/start/prerequisites/).
- To sign in: [GitHub CLI](https://cli.github.com/) after `gh auth login`, or a
  personal access token, as in the Electron app.

## Run, test, and build

To install the dependencies, run this command in the project folder:

```bash
npm install
```

To start the app in development mode, run this command:

```bash
npm run dev
```

To run the Rust and JavaScript tests, run this command:

```bash
npm test
```

To build the app and its installers, run this command:

```bash
npm run build
```

The commands go through `scripts/run.js`, which keeps Rust's build output out
of the project folder. A Rust build writes 1 to 3 GB of files, which a synced
folder such as OneDrive would upload, so the output goes to
`%LOCALAPPDATA%\mergewatch-tauri\target` on Windows, `~/Library/Caches` on
macOS, or `~/.cache` on Linux. To choose another folder, set
`CARGO_TARGET_DIR`. The Windows installer is written to
`target\release\bundle\nsis` in that folder.

## Windows installer

The installer offers to install for you or for everyone, and lets you choose
the folder. A newer installer updates an existing installation in place, and
the uninstaller offers to delete the app's data. Uninstall from **Settings** >
**Apps** > **Installed apps**.

## Notifications during development

Windows names notifications after the Start menu shortcut that the installer
creates. A development build has no shortcut, so it sends notifications under
PowerShell's app ID, and they're labeled **Windows PowerShell**. Installed
builds show **Mergewatch Tauri**. A click opens the app with the PR selected in
both cases.

## Developer switches

- **`MW_USER_DATA`:** Uses a different folder for settings and history.
- **`MW_NO_NOTIFY`:** When set to `1`, sends no notifications.
- **`MW_TEST_NOTIFICATION`:** When set to `1`, sends one notification about
  the first PR shortly after the app starts.
- **`MW_CLICK`:** Clicks the element with this ID 15 seconds after the window
  loads, for example `clear-activity`.
- **`WEBVIEW2_USER_DATA_FOLDER`:** A WebView2 setting, not the app's. Points the
  web view's data at another folder, so test runs leave the installed app's alone.

## Project layout

- `src/`: The window. `bridge.js` provides `window.api`; `gh-analytics.js` and
  `analytics-core.js` load and compute analytics. The rest comes from the
  Electron app.
- `src-tauri/src/main.rs`: Startup, plugins, and commands.
- `src-tauri/src/engine.rs`: Polling, notifications, and changes from the window.
- `src-tauri/src/github.rs`: GitHub requests and host handling.
- `src-tauri/src/diff.rs`: Turns new activity into grouped events.
- `src-tauri/src/status.rs`: Your turn, stale, ready to merge, and ask again.
- `src-tauri/src/notify.rs`: Notifications, including Windows click handling.
- `src-tauri/src/tray.rs` and `window.rs`: The tray, badges, and window.
- `src-tauri/src/merged.rs`: The Merged list's window and order.
- `src-tauri/src/settings.rs`, `store.rs`, `usage.rs`, `quiet.rs`: Settings,
  saved state, the request counter, and quiet hours.
- `test/`: JavaScript tests for analytics. Rust tests sit next to the code.

## License

MIT
