import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.time.LocalTime;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Random;
import java.util.Set;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;

/**
 * Setzt fuer zwei Monitore mit unterschiedlicher Aufloesung jeweils ein
 * zufaelliges Hintergrundbild aus einem eigenen Ordner - im definierten
 * Intervall.
 *
 * Aufruf:
 *   java WallpaperChanger "<Ordner Monitor1>" "<Ordner Monitor2>" <Intervall in Minuten>
 *
 * Beispiel:
 *   java WallpaperChanger "C:\Wallpaper\Monitor1" "D:\Wallpaper\Monitor2" 5
 *
 * Technischer Hintergrund:
 * Windows kennt pro-Monitor-Hintergruende nur ueber die COM-Schnittstelle
 * IDesktopWallpaper (seit Windows 8). Java selbst kann COM nicht direkt
 * ansprechen, daher ruft dieses Programm im festgelegten Intervall ein
 * kleines PowerShell-Skript auf, das diese Schnittstelle nutzt. Das Skript
 * wird beim Start einmalig in eine temporaere .ps1-Datei geschrieben.
 */
public class WallpaperChanger {

    private static final Set<String> IMAGE_EXTENSIONS = Set.of("jpg", "jpeg", "png", "bmp");
    private static final Random RANDOM = new Random();

    private static Path scriptPath;

    public static void main(String[] args) {
        if (args.length != 3) {
            System.err.println("Verwendung: java WallpaperChanger <Ordner Monitor1> <Ordner Monitor2> <Intervall in Minuten>");
            System.exit(1);
            return;
        }

        Path folder1 = Paths.get(args[0]);
        Path folder2 = Paths.get(args[1]);
        long intervalMinutes;

        try {
            intervalMinutes = Long.parseLong(args[2].trim());
            if (intervalMinutes <= 0) {
                throw new NumberFormatException("Intervall muss positiv sein");
            }
        } catch (NumberFormatException e) {
            System.err.println("Das Intervall muss eine positive ganze Zahl (Minuten) sein: " + args[2]);
            System.exit(1);
            return;
        }

        validateFolder(folder1, "Monitor 1");
        validateFolder(folder2, "Monitor 2");

        try {
            scriptPath = writePowerShellScript();
        } catch (IOException e) {
            System.err.println("Konnte das PowerShell-Skript nicht anlegen: " + e.getMessage());
            System.exit(1);
            return;
        }

        System.out.println("Wallpaper Changer gestartet.");
        System.out.println("  Monitor 1: " + folder1.toAbsolutePath());
        System.out.println("  Monitor 2: " + folder2.toAbsolutePath());
        System.out.println("  Intervall: " + intervalMinutes + " Minute(n)");
        System.out.println("Beenden mit Strg+C.");
        System.out.println();

        ScheduledExecutorService scheduler = Executors.newSingleThreadScheduledExecutor();

        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            scheduler.shutdownNow();
            try {
                if (scriptPath != null) {
                    Files.deleteIfExists(scriptPath);
                }
            } catch (IOException ignored) {
                // Aufraeumen ist "best effort", kein Abbruchgrund
            }
        }));

        Runnable task = () -> changeWallpapers(folder1, folder2);
        scheduler.scheduleAtFixedRate(task, 0, intervalMinutes, TimeUnit.MINUTES);

        try {
            scheduler.awaitTermination(Long.MAX_VALUE, TimeUnit.DAYS);
        } catch (InterruptedException ignored) {
            // Programmende ueber Strg+C / Shutdown-Hook
        }
    }

    private static void validateFolder(Path folder, String label) {
        if (!Files.isDirectory(folder)) {
            System.err.println("Ordner fuer " + label + " existiert nicht: " + folder);
            System.exit(1);
        }
        if (listImages(folder).isEmpty()) {
            System.err.println("Ordner fuer " + label + " enthaelt keine unterstuetzten Bilder (jpg, jpeg, png, bmp): " + folder);
            System.exit(1);
        }
    }

    private static List<Path> listImages(Path folder) {
        List<Path> images = new ArrayList<>();
        try (DirectoryStream<Path> stream = Files.newDirectoryStream(folder)) {
            for (Path entry : stream) {
                if (Files.isRegularFile(entry)) {
                    String name = entry.getFileName().toString().toLowerCase(Locale.ROOT);
                    int dot = name.lastIndexOf('.');
                    if (dot >= 0 && IMAGE_EXTENSIONS.contains(name.substring(dot + 1))) {
                        images.add(entry);
                    }
                }
            }
        } catch (IOException e) {
            System.err.println("Konnte Ordner nicht lesen: " + folder + " (" + e.getMessage() + ")");
        }
        return images;
    }

    private static void changeWallpapers(Path folder1, Path folder2) {
        try {
            List<Path> images1 = listImages(folder1);
            List<Path> images2 = listImages(folder2);

            if (images1.isEmpty() || images2.isEmpty()) {
                System.err.println("Mindestens ein Ordner enthaelt aktuell keine Bilder - ueberspringe diesen Durchlauf.");
                return;
            }

            Path image1 = images1.get(RANDOM.nextInt(images1.size()));
            Path image2 = images2.get(RANDOM.nextInt(images2.size()));

            System.out.println("[" + LocalTime.now().withNano(0) + "] Setze Hintergruende: "
                    + image1.getFileName() + " (Monitor 1), " + image2.getFileName() + " (Monitor 2)");

            setWallpapers(image1, image2);
        } catch (Exception e) {
            System.err.println("Fehler beim Aendern des Hintergrunds: " + e.getMessage());
        }
    }

    private static void setWallpapers(Path image1, Path image2) throws IOException, InterruptedException {
        ProcessBuilder pb = new ProcessBuilder(
                "powershell.exe",
                "-NoProfile",
                "-ExecutionPolicy", "Bypass",
                "-File", scriptPath.toAbsolutePath().toString(),
                "-Image1", image1.toAbsolutePath().toString(),
                "-Image2", image2.toAbsolutePath().toString()
        );
        pb.redirectErrorStream(true);
        Process process = pb.start();

        try (BufferedReader reader = new BufferedReader(
                new InputStreamReader(process.getInputStream(), StandardCharsets.UTF_8))) {
            String line;
            while ((line = reader.readLine()) != null) {
                if (!line.isBlank()) {
                    System.out.println("  [PowerShell] " + line);
                }
            }
        }

        int exitCode = process.waitFor();
        if (exitCode != 0) {
            System.err.println("PowerShell-Skript wurde mit Fehlercode " + exitCode + " beendet.");
        }
    }

    private static Path writePowerShellScript() throws IOException {
        Path path = Files.createTempFile("set-wallpaper-", ".ps1");
        Files.write(path, POWERSHELL_SCRIPT.getBytes(StandardCharsets.UTF_8));
        return path;
    }

    // Setzt pro Monitor ein eigenes Hintergrundbild ueber die
    // IDesktopWallpaper-COM-Schnittstelle (seit Windows 8 verfuegbar).
    private static final String POWERSHELL_SCRIPT = """
param(
    [Parameter(Mandatory=$true)][string]$Image1,
    [Parameter(Mandatory=$true)][string]$Image2
)

$ErrorActionPreference = "Stop"

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

[ComImport, Guid("B92B56A9-8B55-4E14-9A89-0199BBB6F93B"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IDesktopWallpaper
{
    void SetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string monitorID, [MarshalAs(UnmanagedType.LPWStr)] string wallpaper);
    [return: MarshalAs(UnmanagedType.LPWStr)]
    string GetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string monitorID);
    [return: MarshalAs(UnmanagedType.LPWStr)]
    string GetMonitorDevicePathAt(uint monitorIndex);
    [return: MarshalAs(UnmanagedType.U4)]
    uint GetMonitorDevicePathCount();
}

[ComImport, Guid("C2CF3110-460E-4fc1-B9D0-8A1C0C9CC4BD")]
public class DesktopWallpaperClass
{
}

public static class WallpaperHelper
{
    public static void SetPerMonitorWallpaper(string[] images)
    {
        IDesktopWallpaper wallpaper = (IDesktopWallpaper)(new DesktopWallpaperClass());

        uint count = wallpaper.GetMonitorDevicePathCount();
        if (count < 1)
        {
            throw new InvalidOperationException("Es wurden keine Monitore gefunden.");
        }

        for (uint i = 0; i < count; i++)
        {
            string monitorId = wallpaper.GetMonitorDevicePathAt(i);
            string image = images[i % (uint)images.Length];
            wallpaper.SetWallpaper(monitorId, image);
            Console.WriteLine("Monitor " + i + " -> " + image);
        }
    }
}
"@

try {
    [WallpaperHelper]::SetPerMonitorWallpaper(@($Image1, $Image2))
}
catch {
    Write-Error ("Fehler beim Setzen der Hintergruende: " + $_.Exception.Message)
    if ($_.Exception.InnerException) {
        Write-Error ("Innere Ausnahme: " + $_.Exception.InnerException.Message)
    }
    exit 1
}
""";
}