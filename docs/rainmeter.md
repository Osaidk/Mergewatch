# Mergewatch for Rainmeter

The Mergewatch skin shows your pull request (PR) counts on the Windows desktop
through [Rainmeter](https://www.rainmeter.net/). It's styled like Rainmeter's
illustro skins, so it fits in next to them.

The Rainmeter feed is optional and starts off. Mergewatch works the same
without Rainmeter, and you can set up the skin at any time, including after you
install Rainmeter later.

The skin shows the following:

- **Your turn:** PRs that wait on you.
- **Failing checks:** PRs whose CI fails.
- **Ready to merge:** Your PRs that can merge now.
- **Waiting on review:** Your PRs that wait on reviewers.
- **Unread:** PRs with activity you haven't seen.
- **Waiting longest:** Your PR that has waited longest for a review, with the
  reviewer and how long, such as `core #7 · Reed Hamilton · 2d`. Hover over it
  to see the whole line.
- **Updated:** The time of Mergewatch's last check.

To open Mergewatch, click the skin's title.

## How it works

After each check, Mergewatch writes the counts to a small text file, the feed.
The skin reads that file every 15 seconds. The feed reuses what the last check
found, so it sends no extra GitHub requests. The skin never contacts GitHub,
and it doesn't need your token.

The skin is made of three files, and Mergewatch handles each one differently:

| File | What it holds | Who changes it |
|---|---|---|
| `%APPDATA%\dev.mergewatch.app\rainmeter\status.txt` | The feed: the counts from the last check. | Mergewatch, after each check. |
| `Mergewatch\Mergewatch.ini` in Rainmeter's skins folder | The skin: its layout, fonts, colors, and text. | You. Mergewatch writes it only when it's missing or when you restore the default. |
| `Mergewatch\@Resources\Mergewatch.inc` in Rainmeter's skins folder | The settings that depend on your computer: the feed's path, Mergewatch's path, and the background. | Mergewatch, when you install the skin and each time Mergewatch starts. |

Rainmeter's skins folder is the `SkinPath` in
`%APPDATA%\Rainmeter\Rainmeter.ini`. By default, it's
`Documents\Rainmeter\Skins`.

The default skin ships with Mergewatch and is in this repository at
[`rainmeter/Mergewatch/Mergewatch.ini`](../rainmeter/Mergewatch/Mergewatch.ini).

## If you don't have Rainmeter

Until Rainmeter is installed, **Settings > Features > Rainmeter feed** is
unavailable, and Settings shows **Get Rainmeter** and **Check again** instead.
Nothing else in Mergewatch changes.

To add Rainmeter later, follow these steps:

1. In Mergewatch, click **Settings**, or press **,** (comma).
2. In **Features**, click **Get Rainmeter**. The Rainmeter website opens in
   your browser.
3. Download and install Rainmeter.
4. Start Rainmeter one time. It creates its skins folder the first time it
   runs.
5. In Mergewatch's Settings, click **Check again**. **Rainmeter feed** becomes
   available.

Settings also checks again each time you open it and each time you switch back
to Mergewatch, so you don't need to restart Mergewatch.

Then add the skin. For steps, see [Add the skin](#add-the-skin).

Mergewatch looks for Rainmeter in `C:\Program Files\Rainmeter` or
`C:\Program Files (x86)\Rainmeter`, and for its skins folder in the places
listed in [How it works](#how-it-works).

## Add the skin

1. In Mergewatch, click **Settings**, or press **,** (comma).
2. In **Features**, select **Rainmeter feed**. The **Install Rainmeter skin**
   button appears.
3. Click **Install Rainmeter skin**. Mergewatch turns on the feed, writes the
   default skin to Rainmeter's skins folder, and asks Rainmeter to load it.
4. Click **Save**.

If Rainmeter is running, the skin appears on your desktop, and Settings says
that it loaded the skin in Rainmeter. Otherwise, load the skin yourself. For
steps, see [Load the skin in Rainmeter](#load-the-skin-in-rainmeter).

The skin shows dashes until Mergewatch finishes its next check, which takes a
few seconds.

When the illustro skins that come with Rainmeter are installed, the skin uses
illustro's background. Otherwise, it uses a plain dark background.

### Load the skin in Rainmeter

To show the skin again after you unload it, in Mergewatch's Settings, click
**Load skin in Rainmeter**. Mergewatch keeps your skin as it is and loads it.

To load it from Rainmeter instead, follow these steps:

1. In the notification area of the taskbar, right-click the Rainmeter icon,
   then click **Manage**.
2. Click **Refresh all**.
3. In the skin list, expand **Mergewatch**, then select **Mergewatch.ini**.
4. Click **Load**.

## Move and arrange the skin

Rainmeter handles the skin's position and behavior, like any other skin:

- **Move it:** Drag the skin. Rainmeter remembers where you put it.
- **Keep it in place:** Right-click the skin, then clear **Settings >
  Draggable**.
- **Show it on top of or behind windows:** Right-click the skin, then choose an
  option in **Settings > Position**.
- **Make it see-through:** Right-click the skin, then choose a value in
  **Settings > Transparency**.

## Customize the skin

After you install it, `Mergewatch.ini` is yours. Change its fonts, colors,
text, layout, or anything else, or replace it with a skin of your own.
Mergewatch doesn't overwrite it when it starts, when it updates, or when you
click **Load skin in Rainmeter**.

To edit the skin, follow these steps:

1. Right-click the skin, then click **Edit skin**. `Mergewatch.ini` opens in
   your text editor.
2. Make your changes, then save the file.
3. Right-click the skin, then click **Refresh skin**.

The `[Variables]` section has the settings that most people change:

| Variable | What it sets | Default |
|---|---|---|
| `fontName` | The font | `Trebuchet MS` |
| `textSize` | The size of the rows, in points | `8` |
| `colorText` | The color of the labels and counts, as red, green, blue, and opacity | `255,255,255,205` |
| `colorFaint` | The color of the secondary text | `255,255,255,120` |

Keep these rules in mind when you edit the skin:

- **Keep the `@Include` line:** `@Include=#@#Mergewatch.inc` reads the feed's
  path, Mergewatch's path, and the background from the include file. Without
  it, the skin can't find the feed.
- **Override, don't edit, the include file:** Mergewatch rewrites
  `Mergewatch.inc` each time it starts, so changes there are lost. To change
  one of its values, set the same variable in `Mergewatch.ini` after the
  `@Include` line. For example, to use a solid background even when illustro
  is installed, add `backgroundMode=2`.
- **Keep the file's encoding:** Mergewatch saves the skin as UTF-16, the
  encoding Rainmeter reads as Unicode. Keep that encoding when you save it, or
  text with characters such as `·` might show as garbled text.

The include file sets these variables:

| Variable | What it sets |
|---|---|
| `statusFile` | The path to the feed |
| `mergewatchExe` | The Mergewatch program that the title opens |
| `backgroundImage` | illustro's background image, or nothing when illustro isn't installed |
| `backgroundMode` | `3` to stretch the background image, or `2` for a solid color |
| `backgroundColor` | The solid background color, as red, green, blue, and opacity |

To build your own skin from scratch, read the feed directly. For its format,
see [Feed format](#feed-format).

## Restore the default skin

To undo your changes, in Mergewatch, click **Settings**, then in **Features**,
click **Restore default skin**. Mergewatch saves your copy as
`Mergewatch.ini.bak` in the same folder, writes the default skin, and reloads
it. Rainmeter doesn't list `.bak` files as skins.

To get your copy back, rename `Mergewatch.ini.bak` to `Mergewatch.ini`, then
refresh the skin. A second restore replaces the earlier `.bak` file.

## Update the skin

When Mergewatch updates, it keeps your skin. To get changes to the default
skin from a newer version of Mergewatch, restore the default skin. For steps,
see [Restore the default skin](#restore-the-default-skin).

A skin from an early version of Mergewatch, before the include file, doesn't
have the `@Include` line. For that skin, Settings shows **Update Rainmeter
skin**. Clicking it saves your old copy as `Mergewatch.ini.bak` and installs
the current default.

## Remove the skin

1. Right-click the skin, then click **Unload skin**.
2. Optional: To delete the skin, delete the `Mergewatch` folder in Rainmeter's
   skins folder.
3. Optional: To stop writing the feed, in Mergewatch, click **Settings**, clear
   **Features > Rainmeter feed**, then click **Save**. Mergewatch deletes the
   feed.

## Troubleshooting

**Rainmeter feed is unavailable in Settings:** Mergewatch didn't find
Rainmeter or its skins folder. Install Rainmeter, start it one time, then
click **Check again**. For details, see
[If you don't have Rainmeter](#if-you-dont-have-rainmeter).

**The skin shows only dashes:** The skin can't read the feed. Check these
causes:

- The feed is off. In **Settings**, make sure **Features > Rainmeter feed** is
  selected.
- Mergewatch hasn't checked yet. Wait for the next check, or click **Check
  now**.
- Mergewatch isn't signed in, so it has no counts. Open Mergewatch and finish
  signing in.
- The skin lost its `@Include` line, or it overrides `statusFile` with a wrong
  path. Restore the default skin, or fix the line by hand.
- The feed file doesn't exist. Make sure
  `%APPDATA%\dev.mergewatch.app\rainmeter\status.txt` exists. If it doesn't,
  turn the feed off and on again, then click **Save**.

**The counts are old:** The skin shows what the last check found. Mergewatch
must be running, even if it's only in the tray, to keep the feed current. The
**Updated** time shows when the last check finished.

**Clicking the title doesn't open Mergewatch:** Mergewatch updates the path in
the include file each time it starts. Start Mergewatch from its new location
one time, then refresh the skin.

## Feed format

The feed is UTF-8 text with one value per line, always in this order:

```ini
[Mergewatch]
Open=12
YourTurn=3
Failing=1
Ready=2
Waiting=4
Unread=5
Oldest=core #7 · Reed Hamilton · 2d
Updated=9:33 AM
End=1
```

The fields mean the following:

- **Open:** All PRs Mergewatch shows.
- **YourTurn, Failing, Ready, Waiting, and Unread:** The counts the skin
  shows.
- **Oldest:** Your PR that has waited longest for a review, or `None`.
- **Updated:** The time of the last check.
- **End:** Always `1`. It marks the end of the file, so a skin can tell that it
  read the whole file.

Mergewatch rewrites the file only when a value changes. It writes a temporary
file first, then renames it, so a skin never reads a half-written file.
