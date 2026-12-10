//! Setzt fuer zwei Monitore mit unterschiedlicher Aufloesung jeweils ein
//! zufaelliges Hintergrundbild aus einem eigenen Ordner - im definierten
//! Intervall.
//!
//! Aufruf:
//!   wallpaperchanger "<Ordner Monitor1>" "<Ordner Monitor2>" <Intervall in Minuten>
//!
//! Beispiel:
//!   wallpaperchanger "C:\Wallpaper\Monitor1" "D:\Wallpaper\Monitor2" 5

// println!/eprintln! brechen mit einer Panic ab, wenn das Schreiben scheitert
// (volle Platte, geschlossene Pipe). Der Wechsel soll dann weiterlaufen.
#![deny(clippy::print_stdout, clippy::print_stderr)]

macro_rules! log {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), $($arg)*);
    }};
}

macro_rules! log_error {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

mod wallpaper;

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::System::SystemInformation::GetLocalTime;

const IMAGE_EXTENSIONS: [&str; 4] = ["jpg", "jpeg", "png", "bmp"];

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            log_error!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// Kehrt nur im Fehlerfall zurueck; beendet wird das Programm mit Strg+C.
fn run(args: &[OsString]) -> Result<(), String> {
    let [folder1, folder2, interval] = args else {
        return Err(
            "Verwendung: wallpaperchanger <Ordner Monitor1> <Ordner Monitor2> <Intervall in Minuten>"
                .to_string(),
        );
    };

    let interval_text = interval.to_string_lossy();
    let interval = parse_interval(&interval_text).ok_or_else(|| {
        format!("Das Intervall muss eine positive ganze Zahl (Minuten) sein: {interval_text}")
    })?;

    let folder1 = validate_folder(Path::new(folder1), "Monitor 1")?;
    let folder2 = validate_folder(Path::new(folder2), "Monitor 2")?;

    wallpaper::init_com().map_err(|e| format!("Konnte COM nicht initialisieren: {e}"))?;

    log!("Wallpaper Changer gestartet.");
    log!("  Monitor 1: {}", folder1.display());
    log!("  Monitor 2: {}", folder2.display());
    log!("  Intervall: {} Minute(n)", interval.as_secs() / 60);
    log!("Beenden mit Strg+C.");
    log!("");

    let mut scheduled = Instant::now();
    loop {
        change_wallpapers(&folder1, &folder2);

        match next_tick(scheduled, interval, Instant::now()) {
            Some(next) => {
                thread::sleep(next.saturating_duration_since(Instant::now()));
                scheduled = next;
            }
            // Intervall jenseits des darstellbaren Zeitraums: nie wieder wechseln.
            None => loop {
                thread::park();
            },
        }
    }
}

fn parse_interval(text: &str) -> Option<Duration> {
    let minutes: u64 = text.trim().parse().ok()?;
    if minutes == 0 {
        return None;
    }
    minutes.checked_mul(60).map(Duration::from_secs)
}

/// Fester Takt. Liegt der naechste Termin schon in der Vergangenheit (etwa nach
/// dem Standby), wird ab jetzt neu gezaehlt statt nachgeholt.
fn next_tick(previous: Instant, interval: Duration, now: Instant) -> Option<Instant> {
    let next = previous.checked_add(interval)?;
    if next > now {
        Some(next)
    } else {
        now.checked_add(interval)
    }
}

/// Prueft den Ordner und liefert seinen absoluten Pfad.
fn validate_folder(folder: &Path, label: &str) -> Result<PathBuf, String> {
    if !folder.is_dir() {
        return Err(format!(
            "Ordner fuer {label} existiert nicht: {}",
            folder.display()
        ));
    }
    if list_images(folder).is_empty() {
        return Err(format!(
            "Ordner fuer {label} enthaelt keine unterstuetzten Bilder (jpg, jpeg, png, bmp): {}",
            folder.display()
        ));
    }
    std::path::absolute(folder)
        .map_err(|e| format!("Ungueltiger Pfad fuer {label}: {} ({e})", folder.display()))
}

/// Alle Bilder direkt im Ordner (nicht rekursiv).
fn list_images(folder: &Path) -> Vec<PathBuf> {
    let report = |e: std::io::Error| {
        log_error!("Konnte Ordner nicht lesen: {} ({e})", folder.display());
    };

    let mut images = Vec::new();
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) => {
            report(e);
            return images;
        }
    };
    for entry in entries {
        match entry {
            Ok(entry) => {
                let path = entry.path();
                // Path::is_file folgt Verknuepfungen.
                if has_image_extension(&path) && path.is_file() {
                    images.push(path);
                }
            }
            Err(e) => {
                report(e);
                break;
            }
        }
    }
    images
}

fn has_image_extension(path: &Path) -> bool {
    let Some(name) = path.file_name() else {
        return false;
    };
    name.to_string_lossy()
        .rsplit_once('.')
        .is_some_and(|(_, extension)| {
            IMAGE_EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

fn change_wallpapers(folder1: &Path, folder2: &Path) {
    let images1 = list_images(folder1);
    let images2 = list_images(folder2);

    let (Some(image1), Some(image2)) = (fastrand::choice(&images1), fastrand::choice(&images2))
    else {
        log_error!(
            "Mindestens ein Ordner enthaelt aktuell keine Bilder - ueberspringe diesen Durchlauf."
        );
        return;
    };

    // SAFETY: GetLocalTime hat keine Vorbedingungen.
    let now = unsafe { GetLocalTime() };
    log!(
        "[{:02}:{:02}:{:02}] Setze Hintergruende: {} (Monitor 1), {} (Monitor 2)",
        now.wHour,
        now.wMinute,
        now.wSecond,
        file_name(image1),
        file_name(image2),
    );

    if let Err(e) = wallpaper::set_per_monitor([image1, image2]) {
        log_error!("Fehler beim Aendern des Hintergrunds: {e}");
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_must_be_a_positive_number_of_minutes() {
        assert_eq!(parse_interval(" 5 "), Some(Duration::from_secs(300)));
        for invalid in ["0", "-1", "1.5", "abc", ""] {
            assert_eq!(parse_interval(invalid), None, "{invalid:?}");
        }
        assert_eq!(parse_interval(&u64::MAX.to_string()), None);
    }

    #[test]
    fn image_filter_ignores_case_and_other_types() {
        for name in ["a.jpg", "b.JPEG", "c.Png", "d.bmp", "mit Umlaut ü.x.png"] {
            assert!(has_image_extension(Path::new(name)), "{name}");
        }
        for name in ["a.gif", "png", "a.png.txt", "a."] {
            assert!(!has_image_extension(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn listing_is_not_recursive_and_skips_directories() {
        let root = std::env::temp_dir().join(format!("wpc-test-{}", std::process::id()));
        fs::create_dir_all(root.join("ordner.png")).unwrap();
        fs::write(root.join("ordner.png").join("tief.png"), b"x").unwrap();
        fs::write(root.join("bild.png"), b"x").unwrap();
        fs::write(root.join("notiz.txt"), b"x").unwrap();

        let images = list_images(&root);
        fs::remove_dir_all(&root).unwrap();

        assert_eq!(images, vec![root.join("bild.png")]);
    }

    #[test]
    fn ticks_keep_the_rate_and_do_not_catch_up() {
        let start = Instant::now();
        let minute = Duration::from_secs(60);

        let on_time = next_tick(start, minute, start + Duration::from_secs(2));
        assert_eq!(on_time, Some(start + minute));

        let after_standby = start + Duration::from_secs(3600);
        let late = next_tick(start, minute, after_standby);
        assert_eq!(late, Some(after_standby + minute));
    }
}
