// A janela: um servidor local que só vive enquanto a página está aberta.
// A página manda /ping a cada poucos segundos; sem ping por 150 s, o processo sai.

use std::net::TcpStream;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, thread};

use serde_json::{Value, json};
use tiny_http::{Header, Request, Response, Server};

use crate::booru::{self, Fonte};
use crate::dados::{self, Presets, Slot};
use crate::video::{self, Site};
use crate::{lively, wall};

static ULTIMO: AtomicU64 = AtomicU64::new(0);
static JA_PINGOU: AtomicBool = AtomicBool::new(false);
static TRAVA: Mutex<()> = Mutex::new(());

const INDEX: &str = include_str!("../ui/index.html");
const TOKENS: &str = include_str!("../ui/tokens.css");
const FONTE_TEXTO: &[u8] = include_bytes!("../ui/fonts/hanken-grotesk-latin.woff2");
const FONTE_MONO: &[u8] = include_bytes!("../ui/fonts/jetbrains-mono-latin.woff2");
const ICONE: &[u8] = include_bytes!("../ui/icone.png");

fn agora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn abrir_janela(url: &str) {
    let chrome = r"C:\Program Files\Google\Chrome\Application\chrome.exe";
    let edge = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe";
    let nav = if std::path::Path::new(chrome).exists() { chrome } else { edge };
    let _ = Command::new(nav).arg(format!("--app={url}")).arg("--window-size=1480,980").spawn();
}

/// Se já tem uma janela aberta, só traz outra pra frente em vez de subir um segundo servidor.
fn porta_viva() -> Option<u16> {
    let porta: u16 = fs::read_to_string(dados::dir_estado().join("porta.txt")).ok()?.trim().parse().ok()?;
    TcpStream::connect_timeout(&([127, 0, 0, 1], porta).into(), Duration::from_millis(300)).ok()?;
    Some(porta)
}

pub fn rodar(abrir: bool) -> Result<(), String> {
    if let Some(p) = porta_viva() {
        if abrir {
            abrir_janela(&format!("http://127.0.0.1:{p}/"));
        }
        return Ok(());
    }
    let server = Server::http("127.0.0.1:0").map_err(|e| format!("servidor: {e}"))?;
    let porta = server.server_addr().to_ip().map(|a| a.port()).ok_or("sem porta")?;
    let _ = fs::write(dados::dir_estado().join("porta.txt"), porta.to_string());
    ULTIMO.store(agora(), Ordering::Relaxed);
    if abrir {
        abrir_janela(&format!("http://127.0.0.1:{porta}/"));
    }
    loop {
        match server.recv_timeout(Duration::from_secs(2)) {
            Ok(Some(req)) => {
                ULTIMO.store(agora(), Ordering::Relaxed);
                thread::spawn(move || atender(req));
            }
            Ok(None) => {}
            Err(e) => return Err(format!("recv: {e}")),
        }
        let parado = agora().saturating_sub(ULTIMO.load(Ordering::Relaxed));
        // janela minimizada: o Chrome segura os timers da aba em uma vez por minuto depois de uns
        // 5 min escondida, então o limite tem que passar de 60 s com folga
        let limite = if JA_PINGOU.load(Ordering::Relaxed) { 150 } else { 90 };
        if parado > limite {
            let _ = fs::remove_file(dados::dir_estado().join("porta.txt"));
            return Ok(());
        }
    }
}

fn cabecalho(nome: &str, valor: &str) -> Header {
    Header::from_bytes(nome.as_bytes(), valor.as_bytes()).expect("cabeçalho válido")
}

fn responder(req: Request, status: u16, tipo: &str, corpo: Vec<u8>) {
    let r = Response::from_data(corpo)
        .with_status_code(status)
        .with_header(cabecalho("Content-Type", tipo))
        .with_header(cabecalho("Cache-Control", if tipo.starts_with("image") { "max-age=3600" } else { "no-store" }));
    let _ = req.respond(r);
}

fn json_ok(req: Request, v: Value) {
    responder(req, 200, "application/json; charset=utf-8", v.to_string().into_bytes());
}

fn json_erro(req: Request, msg: &str) {
    responder(req, 400, "application/json; charset=utf-8", json!({ "erro": msg }).to_string().into_bytes());
}

fn decodificar(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 2;
                } else {
                    out.push(b'%');
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn param(query: &str, nome: &str) -> String {
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == nome)
        .map(|(_, v)| decodificar(v))
        .unwrap_or_default()
}

fn atender(mut req: Request) {
    if let Err(e) = wall::iniciar_com() {
        return json_erro(req, &e);
    }
    let url = req.url().to_owned();
    let (caminho, query) = url.split_once('?').unwrap_or((&url, ""));
    let caminho = caminho.to_owned();
    let query = query.to_owned();
    let mut corpo = String::new();
    let _ = req.as_reader().read_to_string(&mut corpo);
    let body: Value = serde_json::from_str(&corpo).unwrap_or(Value::Null);
    let campo = |k: &str| body.get(k).and_then(Value::as_str).unwrap_or("").to_owned();

    match caminho.as_str() {
        "/" => responder(req, 200, "text/html; charset=utf-8", INDEX.as_bytes().to_vec()),
        "/tokens.css" => responder(req, 200, "text/css; charset=utf-8", TOKENS.as_bytes().to_vec()),
        "/fonts/texto.woff2" => responder(req, 200, "font/woff2", FONTE_TEXTO.to_vec()),
        "/fonts/mono.woff2" => responder(req, 200, "font/woff2", FONTE_MONO.to_vec()),
        "/icone.png" => responder(req, 200, "image/png", ICONE.to_vec()),
        "/ping" => {
            JA_PINGOU.store(true, Ordering::Relaxed);
            json_ok(req, json!({ "ok": true }))
        }
        "/api/estado" => match estado() {
            Ok(v) => json_ok(req, v),
            Err(e) => json_erro(req, &e),
        },
        "/api/acervo" => match dados::acervo() {
            Ok(l) => json_ok(req, json!({ "imagens": l })),
            Err(e) => json_erro(req, &e),
        },
        "/mini" => {
            let p = param(&query, "p");
            let liberado = dados::dentro_do_acervo(&p)
                || wall::monitores().is_ok_and(|ms| ms.iter().any(|m| wall::atual(&m.id).eq_ignore_ascii_case(&p)));
            if !liberado {
                return responder(req, 403, "text/plain", b"fora do acervo".to_vec());
            }
            let lado = param(&query, "s").parse().unwrap_or(400).clamp(64, 1024);
            match wall::miniatura_jpg(&p, lado, &dados::dir_estado().join("miniaturas")) {
                Ok(b) => responder(req, 200, "image/jpeg", b),
                Err(e) => responder(req, 404, "text/plain", e.into_bytes()),
            }
        }
        "/remota" => match booru::miniatura(&param(&query, "u")) {
            Ok((b, tipo)) => responder(req, 200, &tipo, b),
            Err(e) => responder(req, 404, "text/plain", e.into_bytes()),
        },
        "/api/buscar" => {
            let nome = param(&query, "fonte");
            let pagina = param(&query, "pagina").parse().unwrap_or(1).max(1);
            let q = param(&query, "q");
            if let Some(site) = Site::de(&nome) {
                return match video::buscar(site, &q, pagina, param(&query, "retrato") == "1") {
                    Ok((itens, tem_mais)) => json_ok(req, json!({ "posts": itens, "tem_mais": tem_mais })),
                    Err(e) => json_erro(req, &e),
                };
            }
            let Some(fonte) = Fonte::de(&nome) else { return json_erro(req, "fonte desconhecida") };
            match booru::buscar(fonte, &q, pagina) {
                Ok((posts, tem_mais)) => json_ok(req, json!({ "posts": posts, "tem_mais": tem_mais })),
                Err(e) => json_erro(req, &e),
            }
        }
        "/api/videos" => match dados::videos() {
            Ok(l) => json_ok(req, json!({ "videos": l, "lively": lively::instalado() })),
            Err(e) => json_erro(req, &e),
        },
        "/api/video" => {
            let arquivo = campo("arquivo");
            if !dados::dentro_do_acervo(&arquivo) || !dados::eh_video(&arquivo) {
                return json_erro(req, "vídeo fora das pastas do acervo");
            }
            responder_mudanca(req, |p| {
                p.ativo_mut().monitores.insert(campo("monitor"), Slot::Video { arquivo: arquivo.clone() });
                Ok(Some(campo("monitor")))
            })
        }
        "/api/baixar-video" => {
            let Some(site) = Site::de(&campo("fonte")) else { return json_erro(req, "fonte desconhecida") };
            let arquivo = match video::baixar(site, &campo("pagina")) {
                Ok(a) => a,
                Err(e) => return json_erro(req, &e),
            };
            responder_mudanca(req, |p| {
                p.ativo_mut().monitores.insert(campo("monitor"), Slot::Video { arquivo: arquivo.clone() });
                Ok(Some(campo("monitor")))
            })
        }
        "/api/aplicar" => {
            let arquivo = campo("arquivo");
            if !dados::dentro_do_acervo(&arquivo) {
                return json_erro(req, "arquivo fora das pastas do acervo");
            }
            responder_mudanca(req, |p| {
                p.ativo_mut().monitores.insert(campo("monitor"), Slot::Fixa { arquivo: arquivo.clone() });
                Ok(Some(campo("monitor")))
            })
        }
        "/api/slot" => {
            let slot = match campo("tipo").as_str() {
                "parado" => Slot::Parado,
                // fixa e vídeo também entram aqui pro "Desfazer" da janela devolver qualquer slot
                "fixa" if dados::dentro_do_acervo(&campo("arquivo")) => Slot::Fixa { arquivo: campo("arquivo") },
                "video" if dados::dentro_do_acervo(&campo("arquivo")) && dados::eh_video(&campo("arquivo")) => {
                    Slot::Video { arquivo: campo("arquivo") }
                }
                "pasta" if dados::dentro_do_acervo(&(campo("pasta") + "\\x")) => Slot::Pasta { pasta: campo("pasta") },
                "lista" => {
                    let arquivos: Vec<String> = body
                        .get("arquivos")
                        .and_then(Value::as_array)
                        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                        .unwrap_or_default();
                    if arquivos.len() < 2 {
                        return json_erro(req, "marque pelo menos 2 imagens pro rodízio");
                    }
                    if arquivos.iter().any(|a| !dados::dentro_do_acervo(a) || dados::eh_video(a)) {
                        return json_erro(req, "imagem fora das pastas do acervo");
                    }
                    Slot::Lista { arquivos }
                }
                _ => return json_erro(req, "rodízio inválido"),
            };
            // "imagem": o Desfazer devolve também a imagem que estava na tela, não uma sorteada
            let imagem = campo("imagem");
            let devolver = !imagem.is_empty()
                && dados::dentro_do_acervo(&imagem)
                && matches!(slot, Slot::Parado | Slot::Pasta { .. } | Slot::Lista { .. });
            let monitor = campo("monitor");
            let _t = TRAVA.lock();
            let mut p = Presets::carregar();
            p.ativo_mut().monitores.insert(monitor.clone(), slot);
            let r = p
                .gravar()
                .and_then(|_| dados::avancar(&p, Some(&monitor), false))
                .and_then(|_| if devolver { wall::trocar(&monitor, &imagem) } else { Ok(()) })
                .and_then(|_| estado());
            match r {
                Ok(v) => json_ok(req, v),
                Err(e) => json_erro(req, &e),
            }
        }
        "/api/pasta/adicionar" => {
            let escolhida = match wall::escolher_pasta() {
                Ok(Some(p)) => p,
                Ok(None) => return json_ok(req, json!({ "cancelado": true })),
                Err(e) => return json_erro(req, &e),
            };
            match dados::adicionar_pasta(&escolhida).and_then(|_| estado()) {
                Ok(mut v) => {
                    v["adicionada"] = json!(escolhida);
                    json_ok(req, v)
                }
                Err(e) => json_erro(req, &e),
            }
        }
        "/api/pasta/remover" => match dados::remover_pasta(&campo("pasta")).and_then(|_| estado()) {
            Ok(v) => json_ok(req, v),
            Err(e) => json_erro(req, &e),
        },
        "/api/proximo" => {
            let m = campo("monitor");
            responder_mudanca(req, |_| Ok(if m.is_empty() { None } else { Some(m.clone()) }))
        }
        "/api/preset/ativar" => {
            let nome = campo("nome");
            let _t = TRAVA.lock();
            let mut p = Presets::carregar();
            if !p.presets.iter().any(|x| x.nome == nome) {
                return json_erro(req, "preset não existe");
            }
            p.ativo = nome;
            let r = p.gravar().and_then(|_| dados::avancar(&p, None, true));
            match r.and_then(|_| estado()) {
                Ok(v) => json_ok(req, v),
                Err(e) => json_erro(req, &e),
            }
        }
        "/api/preset/salvar" => {
            let nome = campo("nome").trim().to_owned();
            if nome.is_empty() || nome.chars().count() > 40 {
                return json_erro(req, "nome vazio ou longo demais");
            }
            let _t = TRAVA.lock();
            let mut p = Presets::carregar();
            let monitores = p.ativo().monitores.clone();
            if p.presets.iter().any(|x| x.nome == nome) {
                return json_erro(req, "já existe um preset com esse nome");
            }
            p.presets.push(dados::Preset { nome: nome.clone(), monitores });
            p.ativo = nome;
            match p.gravar().and_then(|_| estado()) {
                Ok(v) => json_ok(req, v),
                Err(e) => json_erro(req, &e),
            }
        }
        "/api/preset/renomear" => {
            let (de, para) = (campo("nome"), campo("novo").trim().to_owned());
            if para.is_empty() || para.chars().count() > 40 {
                return json_erro(req, "nome vazio ou longo demais");
            }
            let _t = TRAVA.lock();
            let mut p = Presets::carregar();
            if p.presets.iter().any(|x| x.nome == para) {
                return json_erro(req, "já existe um preset com esse nome");
            }
            let Some(x) = p.presets.iter_mut().find(|x| x.nome == de) else { return json_erro(req, "preset não existe") };
            x.nome = para.clone();
            if p.ativo == de {
                p.ativo = para;
            }
            match p.gravar().and_then(|_| estado()) {
                Ok(v) => json_ok(req, v),
                Err(e) => json_erro(req, &e),
            }
        }
        "/api/preset/apagar" => {
            let nome = campo("nome");
            let _t = TRAVA.lock();
            let mut p = Presets::carregar();
            if p.presets.len() <= 1 {
                return json_erro(req, "precisa sobrar pelo menos um preset");
            }
            p.presets.retain(|x| x.nome != nome);
            if p.ativo == nome {
                p.ativo = p.presets[0].nome.clone();
            }
            match p.gravar().and_then(|_| estado()) {
                Ok(v) => json_ok(req, v),
                Err(e) => json_erro(req, &e),
            }
        }
        "/api/baixar" => {
            let Some(fonte) = Fonte::de(&campo("fonte")) else { return json_erro(req, "fonte desconhecida") };
            let id = body.get("id").and_then(Value::as_u64).unwrap_or(0);
            let arquivo = match booru::baixar(fonte, id) {
                Ok(a) => a,
                Err(e) => return json_erro(req, &e),
            };
            // no modo de montar rodízio a janela só quer o arquivo, sem mexer em monitor
            if body.get("so_baixar").and_then(Value::as_bool) == Some(true) {
                return json_ok(req, json!({ "arquivo": arquivo }));
            }
            let slot = if dados::eh_video(&arquivo) { Slot::Video { arquivo } } else { Slot::Fixa { arquivo } };
            responder_mudanca(req, |p| {
                p.ativo_mut().monitores.insert(campo("monitor"), slot.clone());
                Ok(Some(campo("monitor")))
            })
        }
        _ => responder(req, 404, "text/plain", b"nada aqui".to_vec()),
    }
}

/// Muda o preset ativo, grava, avança o monitor afetado (ou todos) e devolve o estado novo.
fn responder_mudanca(req: Request, mudar: impl FnOnce(&mut Presets) -> Result<Option<String>, String>) {
    let _t = TRAVA.lock();
    let mut p = Presets::carregar();
    let r = mudar(&mut p).and_then(|alvo| {
        p.gravar()?;
        dados::avancar(&p, alvo.as_deref(), false)?;
        estado()
    });
    match r {
        Ok(v) => json_ok(req, v),
        Err(e) => json_erro(req, &e),
    }
}

fn estado() -> Result<Value, String> {
    let p = Presets::carregar();
    let monitores: Vec<Value> = wall::monitores()?
        .iter()
        .enumerate()
        .map(|(n, m)| {
            json!({
                "id": m.id, "n": n + 1, "x": m.x, "y": m.y,
                "largura": m.largura, "altura": m.altura,
                "orientacao": m.orientacao().nome(),
                "atual": wall::atual(&m.id),
                "slot": p.slot(&m.id),
            })
        })
        .collect();
    let presets: Vec<&str> = p.presets.iter().map(|x| x.nome.as_str()).collect();
    Ok(json!({ "monitores": monitores, "presets": presets, "ativo": p.ativo, "pastas": dados::pastas()? }))
}
