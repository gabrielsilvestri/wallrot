// wallrot: wallpaper por monitor, por orientação, com presets.
//   wallrot.exe              avança o preset ativo e sai (é o que a tarefa agendada chama)
//   wallrot.exe ui           abre a janela de presets e galeria; fecha sozinho quando a janela fecha
//   wallrot.exe --relatorio  grava o que o acervo rende em cada monitor, sem trocar nada
//   wallrot.exe --logon      religa os vídeos do preset ativo, se houver; sem vídeo sai na hora
#![windows_subsystem = "windows"]

mod booru;
mod dados;
mod lively;
mod video;
mod wall;
mod web;

use std::fmt::Write as _;
use std::{env, fs, process};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let estado = dados::dir_estado();
    let r = wall::iniciar_com().and_then(|_| match args.first().map(String::as_str) {
        Some("ui") => web::rodar(!args.iter().any(|a| a == "--sem-janela")),
        Some("--relatorio") => relatorio(),
        Some("--logon") => logon(),
        _ => trocar(),
    });
    match r {
        Ok(()) => {
            let _ = fs::remove_file(estado.join("erro.txt"));
        }
        Err(e) => {
            let _ = fs::write(estado.join("erro.txt"), e);
            process::exit(1);
        }
    }
}

fn trocar() -> Result<(), String> {
    let presets = dados::Presets::carregar();
    let trocas = dados::avancar(&presets, None, false)?;
    let mut saida = format!("preset: {}\n", presets.ativo);
    for t in trocas {
        let _ = writeln!(saida, "monitor {}: {}", t.monitor + 1, t.arquivo);
    }
    fs::write(dados::dir_estado().join("atual.txt"), saida).map_err(|e| format!("atual.txt: {e}"))
}

/// No logon só os vídeos voltam (o Windows já guarda as imagens). Preset sem vídeo: sai na hora.
fn logon() -> Result<(), String> {
    let presets = dados::Presets::carregar();
    if !presets.ativo().monitores.values().any(|s| matches!(s, dados::Slot::Video { .. })) {
        return Ok(());
    }
    let monitores = wall::monitores()?;
    dados::sincronizar_videos(&presets, &monitores, None, false)
}

fn relatorio() -> Result<(), String> {
    let acervo = dados::acervo()?;
    let mut saida = String::new();
    for (n, m) in wall::monitores()?.iter().enumerate() {
        let servem = acervo.iter().filter(|i| i.serve(m)).count();
        let _ = writeln!(
            saida,
            "monitor {} ({}x{}, {}): {} imagens servem",
            n + 1,
            m.largura,
            m.altura,
            m.orientacao().nome(),
            servem
        );
    }
    let retrato = acervo.iter().filter(|i| i.orientacao() == wall::Orientacao::Retrato).count();
    let _ = writeln!(saida, "acervo: {} imagens ({} retrato, {} paisagem)", acervo.len(), retrato, acervo.len() - retrato);
    fs::write(dados::dir_estado().join("relatorio.txt"), saida).map_err(|e| format!("relatorio.txt: {e}"))
}
