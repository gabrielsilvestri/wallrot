// O Lively toca os vídeos. Ele só fica aberto enquanto o preset ativo tem vídeo:
// o wallrot abre, manda os comandos e fecha quando o preset volta a ser só de imagem.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows::core::BOOL;

use crate::wall::Monitor;

const SEM_JANELA: u32 = 0x0800_0000;

pub fn exe() -> Option<PathBuf> {
    let padrao = PathBuf::from(r"C:\Program Files\Lively Wallpaper\Lively.exe");
    padrao.exists().then_some(padrao)
}

pub fn instalado() -> bool {
    exe().is_some()
}

pub fn rodando() -> bool {
    instancias() > 0
}

fn instancias() -> usize {
    Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq Lively.exe", "/NH"])
        .creation_flags(SEM_JANELA)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).matches("Lively.exe").count())
        .unwrap_or(0)
}

fn processo_existe(nome: &str) -> bool {
    Command::new("tasklist")
        .args(["/FI", &format!("IMAGENAME eq {nome}"), "/NH"])
        .creation_flags(SEM_JANELA)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains(nome))
        .unwrap_or(false)
}

/// Manda um comando ao Lively aberto. O `Lively.exe <comando>` repassa pro programa aberto e sai;
/// quando o repasse falha ele vira um Lively inteiro e nunca sai (06/12/2026: segurou a janela toda
/// travada). Por isso a espera tem teto: passou de 8 s, o processo morre e o comando volta erro.
fn comando(args: &[&str]) -> Result<(), String> {
    let exe = exe().ok_or("Lively não está instalado")?;
    let mut filho = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(SEM_JANELA)
        .spawn()
        .map_err(|e| format!("Lively: {e}"))?;
    let inicio = Instant::now();
    loop {
        match filho.try_wait() {
            Ok(Some(_)) => return Ok(()),
            Ok(None) if inicio.elapsed() < Duration::from_secs(8) => thread::sleep(Duration::from_millis(100)),
            _ => {
                matar_arvore(filho.id());
                let _ = filho.wait();
                return Err(format!("o Lively não respondeu ao comando {}", args.join(" ")));
            }
        }
    }
}

fn matar_arvore(pid: u32) {
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(SEM_JANELA)
        .status();
}

/// Abre o Lively se ele estiver fechado. Ele só aceita comando depois de subir:
/// mandado antes, o comando abre o programa e se perde.
pub fn garantir() -> Result<(), String> {
    match instancias() {
        1 => return Ok(()),
        0 => {}
        // dois Lively abertos brigam pelos monitores e não aceitam comando: fecha tudo e abre um
        _ => {
            desligar();
        }
    }
    let exe = exe().ok_or("Lively não está instalado")?;
    // sem herdar a saída: quem chamou o wallrot por pipe ficaria esperando o Lively fechar
    Command::new(exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(SEM_JANELA)
        .spawn()
        .map_err(|e| format!("Lively: {e}"))?;
    let inicio = Instant::now();
    while inicio.elapsed() < Duration::from_secs(20) {
        if processo_existe("Lively.Watchdog.exe") {
            thread::sleep(Duration::from_millis(1500));
            return Ok(());
        }
        thread::sleep(Duration::from_millis(300));
    }
    Err("o Lively não subiu em 20 s".into())
}

/// Número da tela no Lively: a ordem do EnumDisplayMonitors, a partir de 1.
/// Não é a numeração da interface (esquerda pra direita) nem o DISPLAYn do Windows.
pub fn indice(m: &Monitor) -> Option<usize> {
    unsafe extern "system" fn coletar(_: HMONITOR, _: HDC, r: *mut RECT, dados: LPARAM) -> BOOL {
        unsafe {
            let lista = &mut *(dados.0 as *mut Vec<RECT>);
            lista.push(*r);
        }
        BOOL(1)
    }
    let mut rects: Vec<RECT> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(coletar), LPARAM(&mut rects as *mut _ as isize));
    }
    rects
        .iter()
        .position(|r| r.left as i64 == m.x && r.top as i64 == m.y && (r.right - r.left) as i64 == m.largura)
        .map(|i| i + 1)
}

pub fn tocar(m: &Monitor, arquivo: &str) -> Result<(), String> {
    let n = indice(m).ok_or("monitor não achado na lista do Lively")?;
    garantir()?;
    comando(&["setwp", "--file", arquivo, "--monitor", &n.to_string()])
}

/// Tira o vídeo de um monitor, pra imagem do Windows aparecer de novo. Só com o Lively aberto:
/// mandado com ele fechado, o comando abre o programa.
pub fn parar(m: &Monitor) {
    if let Some(n) = indice(m) {
        let _ = comando(&["closewp", "--monitor", &n.to_string()]);
    }
}

/// Fecha o Lively matando o processo com a árvore (Watchdog e players de vídeo juntos).
/// O `app --shutdown` pelo comando não é confiável: já abriu um segundo Lively em vez de fechar.
/// Devolve true se havia Lively aberto.
pub fn desligar() -> bool {
    if !rodando() {
        return false;
    }
    let _ = Command::new("taskkill")
        .args(["/IM", "Lively.exe", "/T", "/F"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(SEM_JANELA)
        .status();
    // o /T leva o player de vídeo (filho do Lively); o mpv não se mata por nome porque pode ser
    // um mpv de quem usa o PC. Watchdog solto, de Lively que morreu antes, sai por nome.
    let _ = Command::new("taskkill")
        .args(["/IM", "Lively.Watchdog.exe", "/F"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(SEM_JANELA)
        .status();
    let inicio = Instant::now();
    while rodando() && inicio.elapsed() < Duration::from_secs(3) {
        thread::sleep(Duration::from_millis(150));
    }
    true
}
