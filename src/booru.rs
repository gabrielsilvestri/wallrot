// Busca e download no Danbooru e no yande.re, pela API pública de tags de cada um.
// Vídeo do Danbooru vira wallpaper animado.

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
}

impl Fonte {
    pub fn de(nome: &str) -> Option<Self> {
        match nome {
            "danbooru" => Some(Self::Danbooru),
            "yandere" => Some(Self::Yandere),
            _ => None,
        }
    }
    pub fn nome(self) -> &'static str {
        match self {
            Self::Danbooru => "danbooru",
            Self::Yandere => "yandere",
        }
    }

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
        Fonte::Yandere => {
            let ext = s("file_ext");
            if !["jpg", "jpeg", "png", "webp"].contains(&ext.as_str()) {
                return None;
            }
            Some(Post {
                id: n("id") as u64,
                miniatura: s("preview_url"),
                largura: n("width"),
                altura: n("height"),
                tags: s("tags"),
                video: false,
                arquivo,
                ext,
            })
        }
    }
}

/// Devolve os posts que passaram na trava e se a API tem mais páginas (contado antes do filtro).
pub fn buscar(fonte: Fonte, entrada: &str, pagina: u32) -> Result<(Vec<Post>, bool), String> {
    let tags = limpar_tags(entrada);
    // tag de classificação (rating:) não conta no limite de 2 do Danbooru
    if matches!(fonte, Fonte::Danbooru) && tags.iter().filter(|t| !t.trim_start_matches('-').starts_with("rating:")).count() > 2 {
        return Err("o Danbooru sem conta aceita no máximo 2 tags por busca (rating: não conta)".into());
    }
    let q = tags.join(" ");
    let url = match fonte {
        Fonte::Danbooru => format!(
            "https://danbooru.donmai.us/posts.json?limit=100&page={pagina}&tags={}",
            codificar(q.trim())
        ),
        Fonte::Yandere => {
            format!("https://yande.re/post.json?limit=100&page={pagina}&tags={}", codificar(q.trim()))
        }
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
        Fonte::Yandere => {
            let v = get_json(&format!("https://yande.re/post.json?tags=id:{id}"))?;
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
    ];
    if !permitido.iter().any(|p| url.starts_with(p)) {
        return Err("origem não permitida".into());
    }
    let mut r = agente().get(url).call().map_err(|e| format!("{e}"))?;
    let tipo = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("image/jpeg").to_owned();
    let bytes = r.body_mut().read_to_vec().map_err(|e| format!("{e}"))?;
    Ok((bytes, tipo))
}
