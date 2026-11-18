//! The Rainmeter feed: a small text file with counts from the last check, and a Rainmeter skin
//! that shows it. The feed costs no GitHub requests; it reuses what the last check found.

use crate::model::Pr;
use crate::time::ms;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const HOUR_MS: i64 = 60 * 60 * 1000;

pub fn status_path(dir: &Path) -> PathBuf {
    dir.join("rainmeter").join("status.txt")
}

fn wait_text(since_ms: i64) -> String {
    if since_ms >= DAY_MS { format!("{}d", since_ms / DAY_MS) } else { format!("{}h", (since_ms / HOUR_MS).max(1)) }
}

/// The feed's text, one value per line in a fixed order that the skin reads.
pub fn status_text(prs: &[Pr], unread: &BTreeMap<String, i64>, people: &BTreeMap<String, String>, updated: &str, now: i64) -> String {
    let mine = || prs.iter().filter(|p| p.relation == "author");
    let count = |f: &dyn Fn(&Pr) -> bool| prs.iter().filter(|p| f(p)).count();
    let your_turn = count(&|p| p.your_turn);
    let failing = count(&|p| matches!(p.ci_state.as_deref(), Some("FAILURE" | "ERROR")));
    let ready = count(&|p| p.ready_to_merge);
    let waiting: Vec<&Pr> = mine().filter(|p| p.blocked.as_ref().is_some_and(|b| b.kind == "reviewers")).collect();
    let unread_count = unread.keys().filter(|id| prs.iter().any(|p| &p.id == *id)).count();
    // Your PR that has waited longest for a review, from when its reviewers were asked.
    let oldest = waiting
        .iter()
        .map(|p| {
            let asked = p.requested_at.values().map(|t| ms(t)).min().unwrap_or_else(|| ms(&p.created_at));
            (asked, p)
        })
        .min_by_key(|(asked, _)| *asked)
        .map(|(asked, p)| {
            let who = p.blocked.as_ref().and_then(|b| b.who.first()).map(|l| people.get(l).cloned().unwrap_or_else(|| l.clone()));
            let repo = p.repo.rsplit('/').next().unwrap_or(&p.repo);
            match who {
                Some(who) => format!("{repo} #{} · {who} · {}", p.number, wait_text(now - asked)),
                None => format!("{repo} #{} · {}", p.number, wait_text(now - asked)),
            }
        })
        .unwrap_or_else(|| "None".into());
    format!(
        "[Mergewatch]\nOpen={}\nYourTurn={your_turn}\nFailing={failing}\nReady={ready}\nWaiting={}\nUnread={unread_count}\nOldest={oldest}\nUpdated={updated}\nEnd=1\n",
        prs.len(),
        waiting.len()
    )
}

/// Writes the feed when its text changed. Returns the text written.
pub fn write(dir: &Path, text: &str) -> std::io::Result<()> {
    let path = status_path(dir);
    if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    std::fs::create_dir_all(path.parent().unwrap_or(dir))?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path)
}

/// Removes the feed, for when it's turned off.
pub fn remove(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir.join("rainmeter"));
}

/// Reads Rainmeter's settings file, which is UTF-16 when it starts with a byte order mark.
fn read_ini(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(String::from_utf16_lossy(&units))
    } else {
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// Rainmeter's skins folder, from its settings or the default under Documents.
pub fn skins_dir(documents: Option<PathBuf>) -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    let from_ini = appdata
        .and_then(|a| read_ini(&a.join("Rainmeter").join("Rainmeter.ini")))
        .and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("SkinPath=").map(|p| PathBuf::from(p.trim()))))
        .filter(|p| p.is_dir());
    from_ini.or_else(|| documents.map(|d| d.join("Rainmeter").join("Skins")).filter(|p| p.is_dir()))
}

pub fn rainmeter_exe() -> Option<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|v| std::env::var_os(v))
        .map(|p| PathBuf::from(p).join("Rainmeter").join("Rainmeter.exe"))
        .find(|p| p.is_file())
}

/// The skin, styled like Rainmeter's illustro skins. It uses illustro's background when that
/// skin is installed.
pub fn skin_ini(status: &Path, exe: &Path, illustro_background: bool) -> String {
    let background = if illustro_background {
        "Background=#SKINSPATH#illustro\\@Resources\\Background.png\nBackgroundMode=3\nBackgroundMargins=0,34,0,14"
    } else {
        "BackgroundMode=2\nSolidColor=0,0,0,150"
    };
    let rows = [
        ("YourTurn", "Your turn", 2),
        ("Failing", "Failing checks", 3),
        ("Ready", "Ready to merge", 4),
        ("Waiting", "Waiting on review", 5),
        ("Unread", "Unread", 6),
    ];
    let mut measures = String::new();
    let mut meters = String::new();
    for (i, (key, label, index)) in rows.iter().enumerate() {
        let y = 40 + i * 20;
        measures.push_str(&format!(
            "[measure{key}]\nMeasure=WebParser\nURL=[measureFeed]\nStringIndex={index}\nRegExpSubstitute=1\nSubstitute=\"^$\":\"-\"\n\n"
        ));
        meters.push_str(&format!(
            "[meterLabel{key}]\nMeter=String\nMeterStyle=styleLeftText\nX=10\nY={y}\nW=190\nH=14\nText={label}\n\n\
             [meterValue{key}]\nMeter=String\nMeterStyle=styleRightText\nMeasureName=measure{key}\nX=200\nY=0r\nW=190\nH=14\nText=%1\n\n\
             [meterLine{key}]\nMeter=Image\nSolidColor=255,255,255,15\nX=10\nY={}\nW=190\nH=1\n\n",
            y + 12
        ));
    }
    let oldest_y = 40 + rows.len() * 20;
    format!(
        r#"; Mergewatch for Rainmeter. Mergewatch writes the counts to the feed file after each check.
; Turn the feed on in Mergewatch: Settings > Features > Rainmeter feed.

[Rainmeter]
Update=1000
DynamicWindowSize=1
AccurateText=1
{background}

[Metadata]
Name=Mergewatch
Author=Mergewatch
Information=Your pull requests, from the Mergewatch app. Click the title to open Mergewatch.
Version=1.0

[Variables]
fontName=Trebuchet MS
textSize=8
colorText=255,255,255,205
colorFaint=255,255,255,120
statusFile={status}

[measureFeed]
Measure=WebParser
URL=file://#statusFile#
CodePage=65001
UpdateRate=15
RegExp=(?siU)Open=(.*)\R.*YourTurn=(.*)\R.*Failing=(.*)\R.*Ready=(.*)\R.*Waiting=(.*)\R.*Unread=(.*)\R.*Oldest=(.*)\R.*Updated=(.*)\R

{measures}[measureOldest]
Measure=WebParser
URL=[measureFeed]
StringIndex=7
RegExpSubstitute=1
Substitute="^$":"Turn on the feed in Mergewatch"

[measureUpdated]
Measure=WebParser
URL=[measureFeed]
StringIndex=8

[styleTitle]
StringAlign=Center
StringCase=Upper
StringStyle=Bold
StringEffect=Shadow
FontEffectColor=0,0,0,50
FontColor=#colorText#
FontFace=#fontName#
FontSize=10
AntiAlias=1
ClipString=1

[styleLeftText]
StringAlign=Left
StringStyle=Bold
StringEffect=Shadow
FontEffectColor=0,0,0,20
FontColor=#colorText#
FontFace=#fontName#
FontSize=#textSize#
AntiAlias=1
ClipString=1

[styleRightText]
StringAlign=Right
StringStyle=Bold
StringEffect=Shadow
FontEffectColor=0,0,0,20
FontColor=#colorText#
FontFace=#fontName#
FontSize=#textSize#
AntiAlias=1
ClipString=1

[meterTitle]
Meter=String
MeterStyle=styleTitle
X=100
Y=12
W=190
H=18
Text=Mergewatch
LeftMouseUpAction=["{exe}"]
ToolTipText=Open Mergewatch

{meters}[meterLabelOldest]
Meter=String
MeterStyle=styleLeftText
X=10
Y={oldest_y}
W=190
H=14
Text=Waiting longest

[meterValueOldest]
Meter=String
MeterStyle=styleLeftText
MeasureName=measureOldest
X=10
Y=14r
W=190
H=14
Text=%1
FontColor=#colorFaint#

[meterUpdated]
Meter=String
MeterStyle=styleRightText
MeasureName=measureUpdated
X=200
Y=18r
W=190
H=14
Text=Updated %1
FontColor=#colorFaint#
"#,
        status = status.display(),
        exe = exe.display(),
    )
}

/// Writes the skin as UTF-16 with a byte order mark, the encoding Rainmeter reads as Unicode.
pub fn write_skin(skins: &Path, text: &str) -> std::io::Result<PathBuf> {
    let dir = skins.join("Mergewatch");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("Mergewatch.ini");
    let mut bytes = vec![0xFF, 0xFE];
    for unit in text.replace('\n', "\r\n").encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    std::fs::write(&path, bytes)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Blocked;

    #[test]
    fn status_lists_counts_in_order() {
        let now = ms("2026-11-18T12:00:00Z");
        let waiting = Pr {
            id: "a".into(),
            relation: "author".into(),
            repo: "o/core".into(),
            number: 7,
            created_at: "2026-11-10T00:00:00Z".into(),
            requested_at: BTreeMap::from([("rh".into(), "2026-11-16T12:00:00Z".into())]),
            blocked: Some(Blocked { kind: "reviewers".into(), who: vec!["rh".into()], reason: String::new() }),
            ..Default::default()
        };
        let turn = Pr { id: "b".into(), relation: "review-requested".into(), your_turn: true, ci_state: Some("FAILURE".into()), ..Default::default() };
        let people = BTreeMap::from([("rh".to_string(), "Reed".to_string())]);
        let text = status_text(&[waiting, turn], &BTreeMap::from([("b".into(), 2), ("gone".into(), 1)]), &people, "12:00", now);
        assert_eq!(text, "[Mergewatch]\nOpen=2\nYourTurn=1\nFailing=1\nReady=0\nWaiting=1\nUnread=1\nOldest=core #7 · Reed · 2d\nUpdated=12:00\nEnd=1\n");
    }

    #[test]
    fn skin_points_at_the_feed() {
        let ini = skin_ini(Path::new("C:\\data\\rainmeter\\status.txt"), Path::new("C:\\Program Files\\Mergewatch\\mergewatch.exe"), true);
        assert!(ini.contains("statusFile=C:\\data\\rainmeter\\status.txt"));
        assert!(ini.contains("illustro\\@Resources\\Background.png"));
        assert!(ini.contains("[measureReady]") && ini.contains("StringIndex=4"));
    }
}
