# Mergewatch for Rainmeter

The Mergewatch skin shows your pull request (PR) counts on the Windows desktop
through [Rainmeter](https://www.rainmeter.net/). It's styled like Rainmeter's
illustro skins, so it fits in next to them.

The skin shows the following:

- **Your turn:** PRs that wait on you.
- **Failing checks:** PRs whose CI fails.
- **Ready to merge:** Your PRs that can merge now.
- **Waiting on review:** Your PRs that wait on reviewers.
- **Unread:** PRs with activity you haven't seen.
- **Waiting longest:** Your PR that has waited longest for a review, with the
  reviewer and how long, such as `core #7 · Reed Hamilton · 2d`.
- **Updated:** The time of Mergewatch's last check.

To open Mergewatch, click the skin's title.

## How it works

After each check, Mergewatch writes the counts to a small text file, the feed.
The skin reads that file every 15 seconds. The feed reuses what the last check
found, so it sends no extra GitHub requests. The skin never contacts GitHub,
and it doesn't need your token.

The feed and the skin are in these locations:

| File | Location |
|---|---|
| Feed | `%APPDATA%\dev.mergewatch.app\rainmeter\status.txt` |
| Skin | `Mergewatch\Mergewatch.ini` in Rainmeter's skins folder |

Rainmeter's skins folder is the `SkinPath` in
`%APPDATA%\Rainmeter\Rainmeter.ini`. By default, it's
`Documents\Rainmeter\Skins`.

## Before you begin

- Install Rainmeter from [the Rainmeter website](https://www.rainmeter.net/).
  Mergewatch looks for it in `C:\Program Files\Rainmeter` or
  `C:\Program Files (x86)\Rainmeter`.
- Start Rainmeter at least one time, so it creates its skins folder.
- Optional: Keep the illustro skins that come with Rainmeter. When the
  `illustro` skin folder exists, the Mergewatch skin uses its background.
  Without it, the skin uses a plain dark background.

## Add the skin

1. In Mergewatch, click **Settings**, or press **,** (comma).
2. In **Features**, select **Rainmeter feed**. The **Install Rainmeter skin**
   button appears.
3. Click **Install Rainmeter skin**. Mergewatch turns on the feed, writes the
   skin to Rainmeter's skins folder, and asks Rainmeter to load it.
4. Click **Save**.

If Rainmeter is running, the skin appears on your desktop, and Settings says
**Installed and loaded**. If Settings says only **Installed at**, load the skin
yourself. For steps, see [Load the skin in Rainmeter](#load-the-skin-in-rainmeter).

The skin shows dashes until Mergewatch finishes its next check, which takes a
few seconds.

### Load the skin in Rainmeter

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

## Update the skin

Mergewatch writes the skin only when you click **Install Rainmeter skin**. After
you update Mergewatch, click the button again to get the newest skin. The new
skin replaces `Mergewatch.ini`, so changes you made to that file are lost.

Clicking the button again is also how you fix a skin that points to the wrong
place, for example after you move Mergewatch's install folder.

## Change how the skin looks

To change the skin's text, open `Mergewatch.ini` in a text editor, change the
values in `[Variables]`, save the file, then right-click the skin and click
**Refresh skin**.

The variables control these settings:

| Variable | What it sets | Default |
|---|---|---|
| `fontName` | The font | `Trebuchet MS` |
| `textSize` | The size of the rows, in points | `8` |
| `colorText` | The color of the labels and counts, as red, green, blue, and opacity | `255,255,255,205` |
| `colorFaint` | The color of the secondary text | `255,255,255,120` |
| `statusFile` | The path to the feed | Your feed's path |

Mergewatch saves the file as UTF-16, the encoding Rainmeter reads as Unicode.
Keep that encoding when you save it, or the `·` in **Waiting longest** might
show as garbled text.

## Remove the skin

1. Right-click the skin, then click **Unload skin**.
2. Optional: To delete the skin, delete the `Mergewatch` folder in Rainmeter's
   skins folder.
3. Optional: To stop writing the feed, in Mergewatch, click **Settings**, clear
   **Features > Rainmeter feed**, then click **Save**. Mergewatch deletes the
   feed.

## Troubleshooting

**Settings says "Rainmeter's skins folder wasn't found":** Mergewatch couldn't
find the folder in `Rainmeter.ini` or in `Documents\Rainmeter\Skins`. Start
Rainmeter one time to create the folder, then click **Install Rainmeter skin**
again.

**The skin shows only dashes:** The skin can't read the feed. Check these
causes:

- The feed is off. In **Settings**, make sure **Features > Rainmeter feed** is
  selected.
- Mergewatch hasn't checked yet. Wait for the next check, or click **Check
  now**.
- Mergewatch isn't signed in, so it has no counts. Open Mergewatch and finish
  signing in.
- The feed file doesn't exist. Make sure
  `%APPDATA%\dev.mergewatch.app\rainmeter\status.txt` exists. If it doesn't,
  turn the feed off and on again, then click **Save**.

**The counts are old:** The skin shows what the last check found. Mergewatch
must be running, even if it's only in the tray, to keep the feed current. The
**Updated** time shows when the last check finished.

**Clicking the title doesn't open Mergewatch:** The skin points to the
Mergewatch program it was installed from. If you moved or reinstalled
Mergewatch somewhere else, click **Install Rainmeter skin** again.

## Feed format

To build your own skin, read the feed directly. The feed is UTF-8 text with one
value per line, always in this order:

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
