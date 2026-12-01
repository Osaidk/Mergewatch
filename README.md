# Mergewatch

[![MIT license](https://img.shields.io/github/license/Osaidk/MergeWatch)](LICENSE)
[![Runs on Windows, macOS, and Linux](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-blue)](#requirements)
[![Built with Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app/)
[![Last commit](https://img.shields.io/github/last-commit/Osaidk/MergeWatch)](https://github.com/Osaidk/MergeWatch/commits/main)

Mergewatch is a desktop app that shows your open GitHub pull requests in one
window and notifies you when someone comments, requests changes, approves, or
merges. It works with github.com and GitHub Enterprise Server, and it runs on
Windows, macOS, and Linux. It's built with [Tauri](https://tauri.app/): a Rust
engine and a small web view window, in a 1.8 MB installer.

## Screenshots

The following screenshots use made-up data.

**Pull requests:** Your PRs and the reviews waiting on you, with CI results,
who each PR waits on, and recent activity.

![The Pull requests view, with five of your PRs, three PRs to review, and the Activity panel](docs/screenshots/pull-requests.png)

**Branches:** Your branches in each repository, whether each one is merged, and
a way to prune many at once. Shown in the light theme.

![The Branches view, with branches grouped into blocks by repository](docs/screenshots/branches.png)

**Analytics:** Your commits, pull requests, and review times over 30 days, 90
days, or a year.

![The Analytics view, with totals, weekly charts, and review times](docs/screenshots/analytics.png)

## Install

To install Mergewatch on Windows, run `Mergewatch_0.1.0_x64-setup.exe`. After
you build it, it's in the project's `dist` folder (see
[Build installers](#build-installers)). The installer asks whether to install
for you or for everyone on the computer:

- **For you:** Installs to `%LOCALAPPDATA%\Mergewatch`. No administrator rights
  needed.
- **For everyone:** Installs to `C:\Program Files\Mergewatch`. Asks for
  administrator rights.

You can choose another folder. The installer adds **Mergewatch** to the Start
menu and the desktop. Running a newer installer updates the existing
installation in place and keeps your settings and history.

To uninstall, go to **Settings** > **Apps** > **Installed apps**. The
uninstaller offers to delete the app's data, which is off by default.

The installers aren't code-signed, so Windows SmartScreen and macOS Gatekeeper
show a warning the first time someone opens the app.

## Features

- **One window:** Each open PR appears as a row with its review status, CI
  result, reviewers you're waiting on, and comment count. Select a PR title to
  open the PR on GitHub.
- **Theme:** The theme button, beside **Check now** and **Settings**, chooses
  **Match system**, **Light**, or **Dark**. The window's title bar follows
  your choice, and Mergewatch remembers it.
- **New activity:** A PR with activity you haven't seen has a colored bar and a
  dot. Clicking anywhere on its row marks it as read. So does resting the
  pointer on the row for about a second; passing over it on the way somewhere
  else doesn't count.
- **Notifications:** Notifications for new review requests, your PRs becoming
  ready to merge, comments, review comments, change requests, approvals, failed
  checks, merge conflicts, stale PRs, and merged or closed PRs. Activity from
  one person on one PR arrives as one notification.
- **Pop-ups:** Notifications appear as cards in the bottom-right corner of the
  screen, stay for a few seconds, and slide away. Pointing at them keeps them.
  Select a card to open Mergewatch with that PR selected. A review request card
  has **Open on GitHub**. A ready-to-merge card has a merge button, such as
  **Squash and merge**; select it twice to merge. During presentations and
  full-screen apps, or with pop-ups turned off in **Settings**, the system's
  notifications are used instead.
- **Merge:** Your PRs that GitHub would merge now get a merge button on the
  row. It opens a short form to pick the merge method, starting with the one
  you used last in the repository. Mergewatch pins the merge to the commit you
  saw, so GitHub stops it if someone pushed since the last check.
- **Auto-merge:** Right-click one of your PRs, or open its **⋯** menu, and
  select **Turn on auto-merge** to have GitHub merge it after the required
  reviews and checks pass. The row is labeled **Auto-merge** until it merges or
  you select **Turn off auto-merge**. The repository must allow auto-merge.
- **Add reviewers:** The menu's **Add reviewers** suggests people who changed
  the same files and people who reviewed your other PRs in the repository. You
  can also type logins, or teams as `org/team`.
- **Reply to review threads:** In **Comments**, **Reply** opens a box under the
  thread. **Ctrl+Enter** sends the reply.
- **Copy:** The menu copies the PR's link, its branch name, or a command that
  checks out the branch.
- **Branches:** A third view lists your branches across repositories, grouped
  by repository or by feature, with their commits. Prune many at once, and
  restore them for 30 days. For details, see [Branches](#branches).
- **PRs you reviewed:** After you comment, request changes, or approve, someone
  else's PR stays in the list until it merges or closes, labeled with your
  review. It's **Your turn** when the author replies or pushes after your
  review, unless you approved. The **Reviewed by you** tab lists them.
- **Your turn:** PRs where a reviewer commented or requested changes after
  your last comment, review, or commit are marked **Your turn** and have their
  own tab.
- **Ready to merge:** PRs that are approved, have passing checks or none, and
  have no conflicts are labeled **Ready to merge** and get their own tab. The tab
  appears when at least one PR is ready.
- **Approved:** The **Approved** tab has two parts: your PRs with at least one
  approval, and other people's PRs you approved. Both stay until they merge or
  close. Your PR is labeled **Partially approved** until GitHub considers it
  fully approved.
- **Stale PRs:** PRs with no activity for a set number of days are labeled and
  have their own tab.
- **Checks:** Under each title, every check on the latest commit shows as a dot
  and its name: green when it passed, red when it failed, and a ring while it
  runs or when it was skipped. Failures come first. Select a check to open its
  run on GitHub. Rows with many checks show the first 8 and a **more** button.
- **Approve and review:** On a PR that someone else opened, **Approve** opens a
  short form where you can add a comment and approve. **Review** opens the same
  form to comment or request changes; a request for changes needs a comment.
  The row's **⋯** menu has the same choices. Mergewatch pins the review to the
  commit you saw, so GitHub turns it down if someone pushed since the last
  check. After you approve, the row shows **You approved** until a new commit
  arrives.
- **Review age:** **Waiting on** shows how long each reviewer has had your
  request, such as `Waiting on Sam Lee for 5 days`.
- **Ask again:** After you push to a PR, reviewers who requested changes or
  commented before the push get an **Ask again** button on the row. It asks them
  to review again, and keeps the reviewers already requested.
- **Draft toggle:** The row's **⋯** menu has **Convert to draft** or **Mark ready
  for review**.
- **Snooze and mute:** Snooze a PR's notifications for 1 hour or 1 day, or mute
  them until it closes, from the row's **⋯** menu.
- **Quiet hours:** Notifications are held during quiet hours, then summarized
  in one notification when quiet hours end.
- **Group by repository:** Select **Group by repo**, or press **G**, to group
  PRs under collapsible repository headings.
- **Split panes:** Your PRs appear on top and other people's PRs, the ones that
  ask for your review and the ones you reviewed, appear below under **Reviews**,
  each with its own count and scroll bar. Drag the divider to resize the
  panes, or double-click it to center it. To show one list instead, select
  **Split** or press **V**. Split needs **Include pull requests that request my
  review** in **Settings**. Tabs, search, and sorting apply to both panes.
- **PR size:** Each row shows lines added and removed.
- **Names:** People show by their GitHub profile name when they have one.
- **Side panel:** A scrolling column next to the PR list. See
  [Side panel](#side-panel).
- **Analytics:** A fourth view with your commits, PRs opened and merged,
  reviews given, and median times to first review and to merge, for 30 days,
  90 days, or 1 year. It has weekly charts, review times by week, size against
  time to merge, an activity calendar, rounds of changes, reviews waiting on
  you, a review balance, and a **Where you work** table that ranks repositories
  by your activity, with your rank among each repository's contributors.
  **Export CSV** saves the data.
- **Custom analytics layout:** Select **Customize**, or press **C**, to drag,
  resize, or hide analytics blocks. Hidden blocks don't load their data.
- **Updating indicator:** While a view loads, a line moves under the app bar
  and the status pill shows **Updating…**. It turns green when the view is up to
  date and red when an update fails.
- **Request counter:** **Settings** > **Usage** shows how many requests the app
  sent in the last hour and the last 24 hours, and GitHub's points left.
- **Tray and badge:** The app keeps running in the system tray when you close
  the window, so notifications keep arriving. The tray icon, the Windows
  taskbar button, and the macOS or Linux dock show when PRs have new activity.
- **Any GitHub:** Set the host to `github.com` or to your Enterprise Server
  host, such as `github.example.edu`.
- **Your polling interval:** Choose how often the app checks, from 10 seconds
  to 1 hour. The default is 60 seconds.

## Side panel

The column next to the PR list scrolls, and each section collapses when you
select its heading:

- **Activity:** Comments, reviews, and merges on your PRs. A comment or review
  shows the first two lines of what the person wrote. Pop-up notifications
  quote the start of the comment too. Rows with new
  activity are highlighted until you open them or mark them as read. **Clear**
  empties the list and removes Mergewatch's notifications from the
  notification center. Opening a PR or marking it as read removes that PR's
  notifications.
- **Latest commits:** The newest commit on each PR in the selected tab, such as
  **All** or **Your turn**, with its message, author, branch names, and short
  commit ID. Select a commit to open it on GitHub.
- **Merged:** Your PRs merged in the last 24 hours, grouped by repository. To
  keep them for up to 7 days, change **Keep merged** in **Settings**. The app
  also searches for merges every 15 minutes, so merges that happened while it
  was closed still appear.

Each section shows 8 entries at first. Select **Show all** to see the rest.

To change the panel's width, drag the divider between it and the PR list, or
select the divider and press the left or right arrow key. Double-click the
divider to return to the default width. Titles, commit messages, and branch
names wrap instead of being cut off; long titles stop at three lines, and the
full text appears when you hover over them.

## Unblocking tools

These features target the usual reasons a PR stalls. Each one can be turned off
in **Settings** > **Features**. One extra, the release tracker, starts off.

- **Conflicts and out-of-date branches:** A PR whose branch conflicts with its
  base shows **Resolve on GitHub**, which opens GitHub's conflict editor. A
  branch that is behind its base shows how many commits behind it is, and
  **Update branch** merges the base into it on GitHub, like the button on the PR
  page. Mergewatch compares branches every 10 minutes and after each push.
- **Comments:** A second view, **Comments**, has two modes:
  - **Unresolved threads:** The unresolved review threads on your PRs, each
    with the file and line, the first comment, and every reply. A thread with
    more than three replies shows the latest one until you select **Show
    earlier replies**. Threads where you replied last are dimmed, and **Hide
    threads where you replied last** hides them. **Resolve** marks a thread as
    resolved on GitHub. The tab's count is the number of threads waiting on
    your reply. A row with unresolved threads shows a count; select it to jump
    to them.
  - **All comments:** The conversation comments and reviews on every PR in the
    list, including the ones you review, oldest first. Each PR shows its latest
    four until you ask for the rest. A review shows its decision and summary,
    or the text of its reply when the thread is still open.

  Comments longer than eight lines show **Show more**. The app keeps the
  first 4,000 characters of each comment as plain text, without Markdown
  formatting; select **Open** to read the rest on GitHub.
- **Failed check details:** **Details** under a PR's failed checks shows, for
  each GitHub Actions job, the step that failed and the log lines up to the
  first error. **Re-run failed jobs** runs them again. A check that failed and
  then passed on the same commit in the last 30 days is marked **flaky**.
- **Blocked on:** A chip on each row says who the next step waits on, such as
  **On you**, **On Reed Hamilton**, or **On CI**. Hover over it for the reason,
  such as "Update the branch" or "Needs 1 more approval".
- **Approval progress:** When a repository's branch rules require two or more
  approvals, the row shows progress, such as **1 of 2 approvals**. Code owners
  who still need to review are listed. Rules come from the repository's
  rulesets, which anyone who can read the repository can see. Mergewatch reads
  them once an hour per branch.
- **Changes since your review:** On a PR that requests your review, **Changes
  since your review** opens the diff from the commit you last reviewed to the
  latest commit.
- **Stacked PRs:** A PR that merges into another open PR's branch shows
  **Stacked on #N**, and the lower PR lists the ones stacked on it. When the
  lower PR merges, the upper one shows **Change base to main**, or whichever
  branch the lower PR merged into.
- **Saved views:** Select **+** after the tabs to save a tab that filters by
  repository, label, author, or text. To change or delete it, select the tab,
  then **Edit view**.
- **Mute a repository:** The row's **⋯** menu has **Mute all of** *repository*,
  which stops notifications from every PR in it. Muted repositories are listed
  in **Settings**, where you can unmute them.
- **Standup summary:** The clipboard button in the app bar opens a summary of
  your last working day: PRs merged, opened, and reviewed, what's on you, and
  what waits on others. Edit it, then select **Copy**. On a Monday, the last
  working day is Friday.
- **Quick switcher:** Press **Ctrl+Shift+Alt+M** in any app, or **Ctrl+K** in
  Mergewatch, to search your PRs by title, repository, number, or branch. Press
  **Enter** to open the PR on GitHub, **Shift+Enter** to show it in Mergewatch,
  **Ctrl+C** to copy its link, **Alt+S** to snooze it for 1 hour, or **Alt+M**
  to mark it as read. Opened from another app, the window goes back to the tray
  when you're done. To use a different shortcut, change it in **Settings**.
- **Release tracker (extra):** Each entry in the **Merged** list shows the first
  release that contains it, such as **Released in v1.2**, and the environments
  whose latest successful deployment contains it, such as **Live on
  production**. Mergewatch checks every 15 minutes.

## Branches

The **Branches** view lists your branches on GitHub across the repositories you
pushed to or belong to, and lets you prune the ones you no longer need. A branch
is yours when you made its latest commit or its pull request. To see every
branch in those repositories, select **Everyone's**.

- **By repository:** Each repository is a block that lists its branches, newest
  first. The blocks fill as many columns as the window has room for. A branch
  whose name also exists in other repositories shows **In 3 repos**; select it
  to see them together.
- **By feature:** Branches with the same name in several repositories are
  grouped into blocks, because they usually make up one feature. Branches in one
  repository are listed after them, in columns.
- **Status:** Each branch shows where it stands. **Merged** means every commit
  is in the default branch, or its pull request merged with the branch's latest
  commit, as after a squash merge. **Not merged**, **PR closed**, and **Open
  PR** mark branches with work that isn't in the default branch. Arrows show how
  many commits the branch is ahead of and behind the default branch.
- **Commits:** Select the arrow before a branch to see its commits that aren't
  in the default branch. When it has none, you see its latest commits instead.
- **Filters and search:** The tabs filter by status, and **Stale** shows
  branches with no commits in 30 days. Search matches the branch, repository,
  pull request, and latest commit message.
- **Prune:** Select as many branches as you want, in any repositories, then
  select **Prune**. **Select merged** selects every merged branch shown, and a
  group's checkbox selects all of its branches. Shift-click selects a range.
  Before deleting, the confirmation lists the branches and warns about open pull
  requests, which pruning closes, and about unmerged commits.
- **Restore:** After a prune, **Undo** brings the branches back. For 30 days,
  **Recently pruned** lists pruned branches with **Restore**, which recreates a
  branch at its last commit.

Mergewatch never prunes a default branch, a branch a protection rule keeps, or
a branch in a repository you can't write to. It also skips a branch that has
new commits since the list loaded, so a push from someone else is never lost.
The list loads when you open the view and stays for 10 minutes; press **R** to
load it again. It reads the 40 repositories you pushed to most recently, and up
to 500 branches in each.

## How it works

The app polls GitHub. It doesn't use webhooks, so it needs no admin rights on
your repositories, no changes to them, and no inbound network access.

Most checks are light: one GraphQL request that asks only whether each PR
changed, for about 1 point of GitHub's 5,000-point hourly limit. A PR changed
when its update time, merge state, review decision, draft state, latest commit,
or check results changed. The app then fetches the full details of only those
PRs, 25 per request, for about 1 point. Every 10 minutes, and after you save
settings, a full check fetches every PR's details in one request, for about 9
points when it includes PRs that request your review and PRs you reviewed. If
your GitHub Enterprise Server is too old for light checks, every check is a full
one. Opening **Branches**
costs about 1 point per repository. It reads six repositories per request and
compares up to 50 branches per request, across repositories, so 24 repositories
take about 10 requests.
Review threads are fetched in a separate request, only for your PRs
that changed since the last check, for about 1 point. Comment text comes in
the same requests at no extra cost, because GitHub charges by the number of
items a query can return, not by their size. Branch comparisons run
every 10 minutes, and the merged-PR search and the release tracker every 15
minutes, about 1 point each. Branch rules come from the REST API, which has its
own limit, once an hour per branch, a few at a time. At the default 60-second
interval, the app uses about 150 points per hour. Your own comments
and reviews never produce notifications. If GitHub's rate limit runs low, the
app waits until the limit resets.

The app remembers what it has already seen. If it was closed or your computer
was asleep, it reports what happened in the meantime on the next check.

While you're away, the app checks less often. You're away when the window isn't
on screen and you haven't used the keyboard or mouse for 10 minutes, including
while the computer is locked. Checks then wait at least 5 minutes. When you come
back, a check that's due runs within 15 seconds. This is on Windows only.

The app reads the token from GitHub CLI or the credential store once, and reuses
it for 30 minutes, or until GitHub rejects it. Starting GitHub CLI for every
request would start a process each time, which can show the busy pointer on
Windows.

Polling and file writes run on background threads, so the window never waits
for GitHub or the disk. A check that finds no changes doesn't redraw the window.

The engine is written in Rust and runs in the app's main process: polling,
change detection, notifications, the tray, snooze, quiet hours, settings, the
request counter, and the PR actions. When you close the window, the web view
shuts down and only the engine keeps running, in about 6 MB of memory. The
window is HTML, CSS, and JavaScript in the system's web view: WebView2 on
Windows, WebKit on macOS, and WebKitGTK on Linux. `src/bridge.js` connects it
to the engine. Analytics are computed in the window, because they're needed
only while it's open. Their GitHub requests go through the engine, so the
token never reaches the window, every request is counted, and only reads are
allowed.

WebView2 normally downloads Edge components into the app's data folder, such
as a video DRM module, ad-filter lists, and speech recognition, about 57 MB in
all. Mergewatch uses none of them, so it starts WebView2 with
`--disable-component-update`.

The window redraws only when something changes. Nothing animates while it's
idle: the progress line moves only during an update, running checks show a
steady ring, and the status pill shows how long ago the last check was, with
the countdown in its tooltip. Measured on Windows 11 on 2026-11-19 with the
same account:

| State | Memory | CPU per minute |
|---|---|---|
| Window open, idle | 143–151 MB | 0.7 seconds |
| In the tray | 6 MB | 24 ms |
| Started hidden at sign-in | 3.5 MB | Not measured |

Before these fixes, an animation on the hidden progress line redrew the window
about 60 times a second, and the open window used 8 seconds of CPU a minute
and 179–187 MB.

## Keyboard shortcuts

Shortcuts work when you're not typing in a field.

| Key | Action |
|---|---|
| **1**, **2**, **3**, **4** | Show **Pull requests**, **Comments**, **Branches**, or **Analytics** |
| **Ctrl+K** | Open the quick switcher. Your shortcut in **Settings**, by default **Ctrl+Shift+Alt+M**, opens it from any app. |
| **R** | Refresh, or load branches again in **Branches** |
| **/** | Search pull requests |
| **J**, **K** | Select the next or previous pull request |
| **Enter** or **O** | Open the selected pull request on GitHub |
| **M** | Mark the selected pull request as read |
| **S** | Open the menu for the selected pull request: merge, auto-merge, reviewers, copy, snooze, mute, draft, or ask again. Right-clicking a pull request opens it too. |
| **G** | Group pull requests by repository |
| **V** | Split your pull requests and the ones you review into two panes, or join them |
| **C** | Customize the analytics layout |
| **,** | Open **Settings** |
| **?** | Show all shortcuts |
| **Esc** | Close a menu, dialog, or search, or clear the branch selection |

## Settings

| Setting | Description |
|---|---|
| **GitHub host** | `github.com`, or your Enterprise Server host. |
| **Sign in with** | GitHub CLI, or a personal access token. A token is kept in Windows Credential Manager, the macOS Keychain, or the Linux Secret Service. |
| **Check every** | How often to check, from 10 to 3,600 seconds. GitHub suggests 60 seconds or more. |
| **Include pull requests that request my review** | Adds PRs where you or one of your teams is asked to review, with their own **Review requests** tab, and other people's open PRs you reviewed, with the **Reviewed by you** tab. On by default. Each check then costs more points. See [How it works](#how-it-works). |
| **Ignore activity from bots** | Skips accounts such as `github-actions` and `dependabot[bot]`. |
| **Stale after** | Days without activity before a PR is marked stale. The default is 3. Set it to 0 to turn this off. |
| **Keep merged** | Days merged PRs stay in the side panel's **Merged** list, from 1 to 7. The default is 1. |
| **Notifications** | Shows notifications as Mergewatch pop-ups or as the system's notifications, and turns each notification type on or off. Pop-ups are on by default. |
| **Quiet hours** | Hours, and optionally whole weekends, when notifications are held for one summary. |
| **Usage** | Read-only. Requests sent in the last hour and the last 24 hours, by purpose, and GitHub's points left this hour. Counts restart when the app restarts. |
| **Show my rank in each repository** | Shows or hides ranks in **Where you work**. |
| **Features** | Turns each tool in [Unblocking tools](#unblocking-tools) on or off, and sets the quick switcher's shortcut. The release tracker starts off; the rest start on. |
| **Muted repositories** | Repositories you muted from a row's menu. Appears when there are any. **Unmute** takes effect right away. |
| **Start when I sign in** | Starts the app in the tray when you sign in to your computer. |
| **Keep running in the tray when the window closes** | Closing the window leaves the app in the tray. To quit, use the tray menu. |

## Where the app keeps its files

| What | Windows | macOS | Linux |
|---|---|---|---|
| Settings, history, analytics cache, recently pruned branches | `%APPDATA%\dev.mergewatch.app` | `~/Library/Application Support/dev.mergewatch.app` | `~/.local/share/dev.mergewatch.app` |
| Web view data | `%LOCALAPPDATA%\dev.mergewatch.app\EBWebView` | Managed by macOS | `~/.local/share/dev.mergewatch.app` |
| Saved access token | Windows Credential Manager | Keychain | Secret Service |

## How analytics are counted

- **Commits:** Commits that GitHub links to your account on each repository's
  default branch, from GitHub's contributor statistics, for your 12 most active
  repositories.
- **Rank:** Your position among the repository's contributors by commits in
  the selected period.
- **Pull requests and reviews:** PRs you opened in the period, and your reviews
  on other people's PRs. Up to 300 of each are counted.
- **Time to first review and reviews received:** Only reviews by people count.
  Reviews by bots are excluded.
- **Review times by week:** Time to first review counts in the week the PR was
  opened. Time to merge counts in the week it merged.
- **Size:** Lines added plus lines removed: XS is under 10, S under 100, M under
  500, L under 1,000, and XL 1,000 or more. The same sizes show on each PR row.
- **Rounds of changes:** Change requests by people before the PR merged.
- **Activity by day:** Commits come from commit search, up to 300. Days follow
  your computer's time zone. Beside the calendar, or under it in a narrow
  window, are your active days, longest streak of active days, busiest day,
  average activity on an active day, and activity by weekday.
- **Waiting on your review:** Includes requests to teams you belong to.
- **API use:** One load uses about 15 to 35 requests and is cached for 6 hours.
  Reload refreshes it, at most once a minute. The requests run a few at a time,
  so a load takes a few seconds. **Summary**, **Commits per week**, and **Where
  you work** use most of those requests, so hiding them saves the most. When
  **Include pull requests that request my review** is on, **Waiting on your
  review** uses the PRs from the app's checks and sends no request. Otherwise,
  it uses one request and is cached for 5 minutes.

## Requirements

- [Node.js](https://nodejs.org/) 20 or later.
- [Rust](https://www.rust-lang.org/tools/install), stable.
- On Windows, the Microsoft C++ build tools, which come with Visual Studio's
  **Desktop development with C++** workload, and the WebView2 runtime, which
  Windows 11 includes.
- On Linux, the packages in Tauri's
  [prerequisites](https://tauri.app/start/prerequisites/).
- One of the following ways to sign in to GitHub:
  - **GitHub CLI:** Install [GitHub CLI](https://cli.github.com/) and run
    `gh auth login`. For Enterprise Server, run
    `gh auth login --hostname <your-host>`.
  - **Personal access token:** A classic token with the `repo` scope, or a
    fine-grained token with read access to **Pull requests** and **Metadata**.
    **Ask again** and the draft toggle change PRs, so a fine-grained token needs
    read and write access to **Pull requests** for them.

## Run from source

To run the app from source, follow these steps:

1. In the project folder, install the dependencies:

   ```bash
   npm install
   ```

2. Start the app in development mode:

   ```bash
   npm run dev
   ```

3. In the app, select **Settings**.
4. In **GitHub host**, enter `github.com` or your Enterprise Server host.
5. In **Sign in with**, select **GitHub CLI** or **Access token**. For a token,
   paste it in the field that appears.
6. Select **Test connection**. The app shows your username and how many open
   PRs it found.
7. Select **Save**. The dashboard loads your PRs.

## Build installers

To build the app and the installer for your platform, run this command:

```bash
npm run build
```

When the build finishes, the installer is in the project's `dist` folder:

| Platform | File in `dist` |
|---|---|
| Windows | `Mergewatch_0.1.0_x64-setup.exe` |
| macOS | `Mergewatch_0.1.0_<arch>.dmg` |
| Linux | `Mergewatch_0.1.0_amd64.AppImage` and `Mergewatch_0.1.0_amd64.deb` |

Build each installer on its own platform. To make an update, raise `version` in
`src-tauri/tauri.conf.json` and `package.json` before you build.

The npm commands go through `scripts/run.js`, which keeps Rust's build output
out of the project folder. A Rust build writes 1 to 3 GB of files, which a
synced folder such as OneDrive would upload. The output goes to
`%LOCALAPPDATA%\mergewatch\target` on Windows, `~/Library/Caches/mergewatch` on
macOS, or `~/.cache/mergewatch` on Linux. To choose another folder, set
`CARGO_TARGET_DIR`. The build also leaves the installers in
`target\release\bundle` in that folder.

## Change the icons

The app and tray icons come from the SVG files in `src-tauri/icons/source/`.
After you edit them, generate the icons again.

To make the app icons, follow these steps:

1. From the project folder, run this command. It writes every size to a
   temporary folder:

   ```bash
   npx tauri icon src-tauri/icons/source/icon.svg -o icon-out
   ```

2. Copy `32x32.png`, `64x64.png`, `128x128.png`, `128x128@2x.png`, `icon.png`,
   `icon.ico`, and `icon.icns` from `icon-out` to `src-tauri/icons`.
3. Delete the `icon-out` folder. The other files in it are for mobile and the
   Microsoft Store, which Mergewatch doesn't use.

To make the tray icons, run these commands, then copy each `32x32.png` to
`src-tauri/icons` as `tray.png` and `tray-unread.png`:

```bash
npx tauri icon src-tauri/icons/source/icon.svg -o tray-out -p 32
npx tauri icon src-tauri/icons/source/tray-unread.svg -o tray-unread-out -p 32
```

## Run the tests

To run the Rust and JavaScript tests, run this command:

```bash
npm test
```

The Rust tests cover change detection, grouping, your turn, ready to merge,
ask again, quiet hours, settings, the merged list, and the request counter.
The JavaScript tests cover analytics.

## Troubleshooting

- **"GitHub CLI has no token":** Run `gh auth login --hostname <your-host>`, or
  switch to a personal access token in **Settings**.
- **"GitHub rejected the token (401)":** The token expired or was revoked.
  Create a new one, or sign in to GitHub CLI again.
- **Notifications in development say Windows PowerShell:** Windows names
  notifications after the Start menu shortcut that the installer creates. A
  development build has no shortcut, so it borrows PowerShell's. Installed
  builds show **Mergewatch**.
- **No notifications on macOS:** Allow notifications for Mergewatch in
  **System Settings** > **Notifications**.
- **No tray icon on Linux:** Some GNOME desktops need the AppIndicator
  extension to show tray icons.

## Developer switches

These environment variables help with testing. The app ignores them unless
they're set.

- **`MW_USER_DATA`:** Uses a different folder for settings and history.
- **`MW_NO_NOTIFY`:** When set to `1`, sends no notifications.
- **`MW_LOG_REQUESTS`:** When set to `1`, prints each GitHub request to standard
  error: the first line of each GraphQL query, then the time, purpose, status,
  and URL. It also prints each time the app reads the token. Use it to check
  what a change costs.
- **`MW_TEST_NOTIFICATION`:** When set to `1`, sends one notification about the
  first PR shortly after the app starts, even with `MW_NO_NOTIFY`. When set to
  `ready`, sends a ready-to-merge notification about your first PR, with a
  merge button when you could merge it.
- **`MW_CLICK`:** Clicks the element with this ID 15 seconds after the window
  loads, for example `clear-activity`.
- **`WEBVIEW2_USER_DATA_FOLDER`:** A WebView2 setting, not the app's. Points the
  web view's data at another folder, so test runs leave the installed app's
  alone.

## Project layout

- `src/`: The window: `index.html`, `styles.css`, `renderer.js` for the PR
  list and side panel, and `analytics-view.js`. `bridge.js` provides
  `window.api`. `gh-analytics.js` and `analytics-core.js` load and compute
  analytics. `branches-core.js` loads and groups branches, and
  `branches-view.js` draws the **Branches** view. `popup.html`, `popup.css`, and `popup.js` are the notification
  pop-up.
- `src-tauri/src/main.rs`: Startup, plugins, and commands.
- `src-tauri/src/engine.rs`: Polling, notifications, and changes from the window.
- `src-tauri/src/github.rs`: GitHub requests and host handling.
- `src-tauri/src/diff.rs`: Turns new activity into grouped events.
- `src-tauri/src/status.rs`: Your turn, stale, ready to merge, and ask again.
- `src-tauri/src/notify.rs`: System notifications, including Windows click
  handling.
- `src-tauri/src/popup.rs`: The pop-up window: its cards, size, and place.
- `src-tauri/src/tray.rs` and `window.rs`: The tray, badges, and window.
- `src-tauri/src/merged.rs`: The Merged list's window and order.
- `src-tauri/src/branches.rs`: Pruning and restoring branches, and the list of
  recently pruned branches.
- `src-tauri/src/settings.rs`, `store.rs`, `usage.rs`, `quiet.rs`: Settings,
  saved state, the request counter, and quiet hours.
- `src-tauri/icons/source/`: The app icon and the tray icon with its unread
  dot, as SVG. To change the icons, see [Change the icons](#change-the-icons).
- `scripts/run.js`: Runs Tauri and Cargo with the build output outside the
  project, and copies installers into `dist`.
- `test/`: JavaScript tests for analytics and branches. Rust tests sit next to the code.

## History

Mergewatch started as an Electron app called PR Dashboard. The `electron`
branch keeps that version's full history. Moving to Tauri, measured on
Windows 11 on 2026-11-18 with the same account and PRs:

| What | Electron | Tauri |
|---|---|---|
| Installer | 115.8 MB | 1.8 MB |
| Installed app | 357 MB | 4.8 MB |
| Window open | 183 MB | 139 MB |
| In the tray | 154 MB | 6 MB |
| Started hidden at sign-in | 53 MB | 3 MB |
| CPU in the tray, per minute | 31 ms | 31 ms |

Memory is the private working set, which Task Manager shows, for the app and
all its processes.

## Contributing

Bug reports, ideas, and pull requests are welcome. For how to set up the
project and send a change, see [CONTRIBUTING.md](CONTRIBUTING.md). Everyone
who takes part follows the [code of conduct](CODE_OF_CONDUCT.md). To report a
security problem privately, see the [security policy](SECURITY.md).

## License

Mergewatch is released under the [MIT license](LICENSE).
