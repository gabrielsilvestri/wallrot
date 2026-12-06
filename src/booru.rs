// Busca e download nos boorus (Danbooru, yande.re, Gelbooru, Sakugabooru), pela API pública de tags
// de cada um. Vídeo (Danbooru, Gelbooru, Sakugabooru) vira wallpaper animado.
// O Gelbooru pode pedir chave: a linha "&api_key=...&user_id=..." da página de opções da conta vai
// num gelbooru.txt ao lado do exe.

use std::fs;
use std::io;
use std::sync::OnceLock;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use ureq::Agent;
use ureq::config::Config;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::dados;

// navegador de verdade cai no bloqueio do Cloudflare do Danbooru; identificar o programa passa
const UA: &str = "wallrot/0.1 (personal wallpaper tool)";

pub fn agente() -> &'static Agent {
    static A: OnceLock<Agent> = OnceLock::new();
    A.get_or_init(|| {
        Config::builder()
            // raízes do Windows: o pacote embutido não fecha a cadeia do MoeWalls
            .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build())
            .timeout_global(Some(Duration::from_secs(90)))
            .user_agent(UA)
            .build()
            .new_agent()
    })
}

#[derive(Clone, Copy)]
pub enum Fonte {
    Danbooru,
    Yandere,
    Gelbooru,
    Sakugabooru,
}

impl Fonte {
    pub fn de(nome: &str) -> Option<Self> {
        match nome {
            "danbooru" => Some(Self::Danbooru),
            "yandere" => Some(Self::Yandere),
            "gelbooru" => Some(Self::Gelbooru),
            "sakugabooru" => Some(Self::Sakugabooru),
            _ => None,
        }
    }
    pub fn nome(self) -> &'static str {
        match self {
            Self::Danbooru => "danbooru",
            Self::Yandere => "yandere",
            Self::Gelbooru => "gelbooru",
            Self::Sakugabooru => "sakugabooru",
        }
    }
    /// Moebooru: yande.re e Sakugabooru têm a mesma API.
    fn moebooru(self) -> Option<&'static str> {
        match self {
            Self::Yandere => Some("https://yande.re"),
            Self::Sakugabooru => Some("https://www.sakugabooru.com"),
            _ => None,
        }
    }
}

/// "&api_key=...&user_id=..." do gelbooru.txt, se existir.
fn chave_gelbooru() -> String {
    fs::read_to_string(dados::dir_exe().join("gelbooru.txt"))
        .map(|t| t.trim().to_owned())
        .ok()
        .filter(|t| t.starts_with('&') && !t.contains(char::is_whitespace))
        .unwrap_or_default()
}

/// Erro de rede do Gelbooru em frase que a pessoa entende (o site é bloqueado em algumas redes).
fn erro_de(fonte: Fonte, e: String) -> String {
    // 11001/11004: o nome não resolve; 10061: conexão recusada (bloqueio por hosts aponta pra 0.0.0.0)
    let rede = ["resolve", "dns", "connect", "host", "refused", "os error 11001", "os error 11004", "os error 10061"]
        .iter()
        .any(|p| e.to_lowercase().contains(p));
    match fonte {
        Fonte::Gelbooru if rede => "o Gelbooru não abre neste PC: o site está bloqueado na rede ou fora do ar".into(),
        Fonte::Gelbooru if e.contains("401") || e.contains("403") => {
            "o Gelbooru pediu chave: ponha a linha &api_key=...&user_id=... da sua conta num gelbooru.txt ao lado do wallrot.exe".into()
        }
        _ => e,
    }
}

fn ext_de(url: &str) -> String {
    url.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}

#[derive(Serialize)]
pub struct Post {
    pub id: u64,
    pub miniatura: String,
    pub largura: i64,
    pub altura: i64,
    pub tags: String,
    pub video: bool,
    #[serde(skip)]
    pub arquivo: String,
    #[serde(skip)]
    pub ext: String,
}

fn get_json(url: &str) -> Result<Value, String> {
    let mut r = agente().get(url).call().map_err(|e| format!("{url}: {e}"))?;
    let texto = r.body_mut().read_to_string().map_err(|e| format!("leitura: {e}"))?;
    serde_json::from_str(&texto).map_err(|e| format!("json: {e}"))
}

pub fn codificar(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b':' | b'(' | b')' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Limpa o que a pessoa digitou: espaço entre palavras de uma tag vira sublinhado só se ela
/// usar vírgula; sem vírgula, cada palavra é uma tag.
pub fn limpar_tags(entrada: &str) -> Vec<String> {
    let brutas: Vec<String> = if entrada.contains(',') {
        entrada.split(',').map(|t| t.trim().replace(' ', "_")).collect()
    } else {
        entrada.split_whitespace().map(str::to_owned).collect()
    };
    brutas
        .into_iter()
        .map(|t| t.to_lowercase())
        .filter(|t| !t.is_empty())
        .collect()
}

fn post_de(fonte: Fonte, p: &Value) -> Option<Post> {
    let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let n = |k: &str| p.get(k).and_then(Value::as_i64).unwrap_or(0);
    let arquivo = s("file_url");
    if arquivo.is_empty() {
        return None; // post restrito vem sem arquivo
    }
    match fonte {
        Fonte::Danbooru => {
            let ext = s("file_ext");
            if !["jpg", "jpeg", "png", "webp", "mp4", "webm"].contains(&ext.as_str()) {
                return None; // gif e ugoira (zip) ficam de fora
            }
            // a variante de 360 px fica nítida na grade; a de 180 é o plano B
            let variantes = p.pointer("/media_asset/variants").and_then(Value::as_array);
            let mini = variantes
                .and_then(|vs| vs.iter().find(|v| v.get("type").and_then(Value::as_str) == Some("360x360")))
                .and_then(|v| v.get("url").and_then(Value::as_str))
                .map(str::to_owned)
                .unwrap_or_else(|| s("preview_file_url"));
            Some(Post {
                id: n("id") as u64,
                miniatura: mini,
                largura: n("image_width"),
                altura: n("image_height"),
                tags: s("tag_string_character") + " " + &s("tag_string_copyright"),
                video: dados::eh_video(&format!("x.{ext}")),
                arquivo,
                ext,
            })
        }
        Fonte::Yandere | Fonte::Sakugabooru => {
            let ext = s("file_ext");
            let aceitas: &[&str] = if matches!(fonte, Fonte::Sakugabooru) {
                &["jpg", "jpeg", "png", "webp", "mp4", "webm"]
            } else {
                &["jpg", "jpeg", "png", "webp"]
            };
            if !aceitas.contains(&ext.as_str()) {
                return None;
            }
            Some(Post {
                id: n("id") as u64,
                miniatura: s("preview_url"),
                largura: n("width"),
                altura: n("height"),
                tags: s("tags"),
                video: dados::eh_video(&format!("x.{ext}")),
                arquivo,
                ext,
            })
        }
        Fonte::Gelbooru => {
            let ext = ext_de(&arquivo);
            if !["jpg", "jpeg", "png", "webp", "mp4", "webm"].contains(&ext.as_str()) {
                return None;
            }
            // vídeo do Gelbooru não tem preview_url de imagem em alguns posts: cai no sample
            let mini = [s("preview_url"), s("sample_url")].into_iter().find(|u| !u.is_empty() && !dados::eh_video(u)).unwrap_or_default();
            Some(Post {
                id: n("id") as u64,
                miniatura: mini,
                largura: n("width"),
                altura: n("height"),
                tags: s("tags"),
                video: dados::eh_video(&format!("x.{ext}")),
                arquivo,
                ext,
            })
        }
    }
}

/// Posts da resposta do Gelbooru: {"@attributes":{...,"count":N},"post":[...]} (sem "post" quando vazio).
fn posts_gelbooru(v: &Value) -> (Vec<Value>, i64) {
    let total = v.pointer("/@attributes/count").and_then(Value::as_i64).unwrap_or(0);
    let lista = match v.get("post") {
        Some(Value::Array(a)) => a.clone(),
        Some(p @ Value::Object(_)) => vec![p.clone()],
        _ => Vec::new(),
    };
    (lista, total)
}

fn url_gelbooru(extra: &str) -> String {
    format!("https://gelbooru.com/index.php?page=dapi&s=post&q=index&json=1{extra}{}", chave_gelbooru())
}

/// Devolve os posts que passaram na trava e se a API tem mais páginas (contado antes do filtro).
pub fn buscar(fonte: Fonte, entrada: &str, pagina: u32) -> Result<(Vec<Post>, bool), String> {
    let tags = limpar_tags(entrada);
    // tag de classificação (rating:) não conta no limite de 2 do Danbooru
    if matches!(fonte, Fonte::Danbooru) && tags.iter().filter(|t| !t.trim_start_matches('-').starts_with("rating:")).count() > 2 {
        return Err("o Danbooru sem conta aceita no máximo 2 tags por busca (rating: não conta)".into());
    }
    let q = tags.join(" ");
    if let Fonte::Gelbooru = fonte {
        // pid começa em 0
        let url = url_gelbooru(&format!("&limit=100&pid={}&tags={}", pagina - 1, codificar(q.trim())));
        let v = get_json(&url).map_err(|e| erro_de(fonte, e))?;
        let (lista, total) = posts_gelbooru(&v);
        let tem_mais = total > pagina as i64 * 100;
        return Ok((lista.iter().filter_map(|p| post_de(fonte, p)).collect(), tem_mais));
    }
    let url = match fonte.moebooru() {
        Some(base) => format!("{base}/post.json?limit=100&page={pagina}&tags={}", codificar(q.trim())),
        None => format!(
            "https://danbooru.donmai.us/posts.json?limit=100&page={pagina}&tags={}",
            codificar(q.trim())
        ),
    };
    let v = get_json(&url)?;
    if let Some(msg) = v.get("message").and_then(Value::as_str) {
        return Err(msg.to_owned());
    }
    let lista = v.as_array().ok_or("resposta inesperada da API")?;
    Ok((lista.iter().filter_map(|p| post_de(fonte, p)).collect(), lista.len() >= 100))
}

/// Busca o post de novo pelo id (a interface não manda URL de arquivo) e baixa pra pasta do acervo.
pub fn baixar(fonte: Fonte, id: u64) -> Result<String, String> {
    let post = match fonte {
        Fonte::Danbooru => post_de(fonte, &get_json(&format!("https://danbooru.donmai.us/posts/{id}.json"))?),
        Fonte::Gelbooru => {
            let v = get_json(&url_gelbooru(&format!("&id={id}"))).map_err(|e| erro_de(fonte, e))?;
            posts_gelbooru(&v).0.first().and_then(|p| post_de(fonte, p))
        }
        Fonte::Yandere | Fonte::Sakugabooru => {
            let base = fonte.moebooru().unwrap_or_default();
            let v = get_json(&format!("{base}/post.json?tags=id:{id}"))?;
            v.as_array().and_then(|a| a.first()).and_then(|p| post_de(fonte, p))
        }
    }
    .ok_or("post indisponível ou sem arquivo")?;

    let pasta = if post.video { dados::dir_animados(fonte.nome())? } else { dados::dir_baixados(fonte.nome())? };
    let destino = pasta.join(format!("{}-{id}.{}", fonte.nome(), post.ext));
    if destino.exists() {
        return Ok(destino.to_string_lossy().into_owned());
    }
    let tmp = destino.with_extension("parcial");
    let mut r = agente().get(&post.arquivo).call().map_err(|e| format!("download: {e}"))?;
    {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
        io::copy(&mut r.body_mut().as_reader(), &mut f).map_err(|e| format!("download: {e}"))?;
    }
    fs::rename(&tmp, &destino).map_err(|e| format!("{}: {e}", destino.display()))?;
    Ok(destino.to_string_lossy().into_owned())
}

/// Miniatura remota passada pelo servidor (o Cloudflare do Danbooru barra o navegador).
pub fn miniatura(url: &str) -> Result<(Vec<u8>, String), String> {
    let permitido = [
        "https://cdn.donmai.us/",
        "https://assets.yande.re/",
        "https://files.yande.re/",
        "https://moewalls.com/wp-content/",
        "https://wallpaperwaifu.com/wp-content/",
        "https://motionbgs.com/i/",
        "https://www.desktophut.com/images/",
        "https://www.sakugabooru.com/data/",
    ];
    // o Gelbooru serve de vários hosts (img3, img4, video-cdn...)
    let gelbooru = url
        .strip_prefix("https://")
        .and_then(|r| r.split('/').next())
        .is_some_and(|h| h.ends_with(".gelbooru.com") && h.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'));
    if !gelbooru && !permitido.iter().any(|p| url.starts_with(p)) {
        return Err("origem não permitida".into());
    }
    let mut r = agente().get(url).call().map_err(|e| format!("{e}"))?;
    let tipo = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("image/jpeg").to_owned();
    let bytes = r.body_mut().read_to_vec().map_err(|e| format!("{e}"))?;
    Ok((bytes, tipo))
}
