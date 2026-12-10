//! Zugriff auf die COM-Schnittstelle IDesktopWallpaper (seit Windows 8), die
//! einzige Moeglichkeit, pro Monitor einen eigenen Hintergrund zu setzen.

use std::path::Path;

use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
use windows::core::{HSTRING, Result};

/// Initialisiert COM fuer den aktuellen Thread. Einmal vor dem ersten
/// Aufruf von [`set_per_monitor`] noetig.
pub fn init_com() -> Result<()> {
    // SAFETY: Aufruf ohne Zeiger; COM bleibt bis zum Programmende aktiv.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() }
}

/// Setzt die Bilder abwechselnd auf alle Monitore (Index 0 erhaelt das erste).
pub fn set_per_monitor(images: [&Path; 2]) -> Result<()> {
    // Bei jedem Aufruf neu erzeugen: nach einem Neustart des Explorers waere
    // ein aufbewahrtes Objekt unbrauchbar.
    // SAFETY: COM wurde ueber init_com() auf diesem Thread initialisiert.
    let desktop: IDesktopWallpaper =
        unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)? };

    // SAFETY: gueltiges COM-Objekt, keine Zeigerargumente.
    let count = unsafe { desktop.GetMonitorDevicePathCount()? };
    if count < 1 {
        log_error!("Es wurden keine Monitore gefunden.");
        return Ok(());
    }

    for index in 0..count {
        let image = images[index as usize % images.len()];
        let wide_image = HSTRING::from(image.as_os_str());

        // Ein Fehler (etwa bei einem abgesteckten Monitor) darf die uebrigen
        // Monitore nicht ueberspringen.
        // SAFETY: monitor_id stammt von COM, bleibt bis zum CoTaskMemFree
        // gueltig und wird danach nicht mehr verwendet.
        let result = unsafe {
            desktop
                .GetMonitorDevicePathAt(index)
                .and_then(|monitor_id| {
                    let result = desktop.SetWallpaper(monitor_id, &wide_image);
                    CoTaskMemFree(Some(monitor_id.0 as *const _));
                    result
                })
        };

        match result {
            Ok(()) => log!("  Monitor {index} -> {}", image.display()),
            Err(e) => log_error!("Fehler beim Aendern des Hintergrunds (Monitor {index}): {e}"),
        }
    }
    Ok(())
}
