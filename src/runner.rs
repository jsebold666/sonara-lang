use std::process::Command;

// Caminhos onde sclang pode estar instalado.
// Caminhos absolutos do app bundle vêm PRIMEIRO: quando sclang é executado via
// symlink ele não consegue encontrar sua SCClassLibrary (busca relativa ao
// executável). Usando o caminho real do bundle o SC resolve os caminhos corretamente.
const SCLANG_CANDIDATES: &[&str] = &[
    "/Applications/SuperCollider.app/Contents/MacOS/sclang",
    "/Applications/SuperCollider 3.app/Contents/MacOS/sclang",
    "/opt/homebrew/bin/sclang",
    "/usr/local/bin/sclang",
    "/usr/bin/sclang",
    "sclang", // PATH-based por último (symlinks podem não funcionar corretamente)
];

// Caminhos onde ffplay pode estar instalado
const FFPLAY_CANDIDATES: &[&str] = &[
    "ffplay",
    "/opt/homebrew/bin/ffplay",
    "/usr/local/bin/ffplay",
    "/usr/bin/ffplay",
];

fn find_executable(candidates: &[&str]) -> Option<String> {
    for &candidate in candidates {
        let result = if candidate.contains('/') {
            // caminho absoluto: verifica se o arquivo existe e é executável
            std::fs::metadata(candidate)
                .map(|m| m.is_file())
                .unwrap_or(false)
        } else {
            // nome simples: tenta via PATH com `which`/`command -v`
            Command::new("sh")
                .args(["-c", &format!("command -v {}", candidate)])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        };
        if result {
            return Some(candidate.to_string());
        }
    }
    None
}

pub fn play_wav(wav_path: &str) -> Result<(), String> {
    eprintln!("Playing...");
    let ffplay = find_executable(FFPLAY_CANDIDATES)
        .ok_or_else(|| "ffplay not found. Install FFmpeg: https://ffmpeg.org/download.html".to_string())?;

    let status = Command::new(&ffplay)
        .args(["-nodisp", "-autoexit", wav_path])
        .status()
        .map_err(|e| format!("failed to run {}: {}", ffplay, e))?;

    if !status.success() {
        return Err(format!("playback failed with code: {}", status));
    }
    Ok(())
}

pub fn run_sclang(scd_path: &str) -> Result<(), String> {
    eprintln!("Rendering audio...");
    let sclang = find_executable(SCLANG_CANDIDATES).ok_or_else(|| {
        "SuperCollider (sclang) not found.\n  \
         macOS:  brew install supercollider  OR  download from https://supercollider.github.io/downloads\n  \
         Linux:  sudo apt install supercollider  (Ubuntu/Debian)\n  \
         Linux:  sudo dnf install supercollider  (Fedora)\n  \
         Run ./dev-setup.sh to install automatically."
            .to_string()
    })?;

    // Usa .status() para herdar stdin/stdout/stderr do processo pai.
    // Importante: .output() captura os pipes e o sclang falha quando não consegue
    // escrever no stdout (postln → SIGPIPE), mesmo que o render tenha funcionado.
    let status = Command::new(&sclang)
        .arg(scd_path)
        .status()
        .map_err(|e| format!("failed to run {}: {}", sclang, e))?;

    // sclang chama 0.exit dentro do action do recordNRT quando o render termina.
    // Se o exit code for diferente de 0, ou a class library não estava compilada,
    // tenta uma segunda vez (na primeira execução o SC compila e salva o cache).
    if !status.success() {
        eprintln!("  (retrying — SuperCollider may be compiling its class library...)");
        let retry = Command::new(&sclang)
            .arg(scd_path)
            .status()
            .map_err(|e| format!("failed to run {}: {}", sclang, e))?;
        if !retry.success() {
            return Err(format!("audio render failed (exit code: {}). Run the command again — SuperCollider may need one extra run to finish setting up.", retry));
        }
    }

    Ok(())
}

pub fn wav_to_mp3(wav_path: &str, mp3_path: &str) -> Result<(), String> {
    eprintln!("Converting to MP3...");

    let ffmpeg = Command::new("ffmpeg")
        .args(["-y", "-i", wav_path, "-codec:a", "libmp3lame", "-qscale:a", "2", mp3_path])
        .status();

    if let Ok(s) = ffmpeg {
        if s.success() {
            return Ok(());
        }
    }

    let lame = Command::new("lame")
        .args(["--preset", "standard", wav_path, mp3_path])
        .status()
        .map_err(|e| format!("converter not found — run install.sh to set up dependencies: {}", e))?;

    if lame.success() {
        Ok(())
    } else {
        Err("MP3 conversion failed. Run install.sh to set up dependencies.".to_string())
    }
}
