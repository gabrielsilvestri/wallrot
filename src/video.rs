// Busca e download de wallpaper animado no MoeWalls, WallpaperWaifu, MotionBGs e DesktopHut.
// Nenhum tem API: a busca lê o HTML da página de resultados e o download acha o link do vídeo
// na página dele. MoeWalls e WallpaperWaifu (WordPress) dão um token no botão de baixar;
// MotionBGs tem /dl/hd/<id>/; DesktopHut põe o mp4 direto num link de media.desktophut.com.

use std::{fs, io};

use serde::Serialize;

use crate::{booru, dados};

#[derive(Clone, Copy)]
pub enum Site {
    MoeWalls,
    Waifu,
    MotionBgs,
    DesktopHut,
}

impl Site {
    pub fn de(nome: &str) -> Option<Self> {
        match nome {
            "moewalls" => Some(Self::MoeWalls),
            "wallpaperwaifu" => Some(Self::Waifu),
            "motionbgs" => Some(Self::MotionBgs),
            "desktophut" => Some(Self::DesktopHut),
            _ => None,
        }
    }
    pub fn nome(self) -> &'static str {
        match self {
            Self::MoeWalls => "moewalls",
            Self::Waifu => "wallpaperwaifu",
            Self::MotionBgs => "motionbgs",
            Self::DesktopHut => "desktophut",
        }
    }
    fn base(self) -> &'static str {
        match self {
            Self::MoeWalls => "https://moewalls.com/",
            Self::Waifu => "https://wallpaperwaifu.com/",
            Self::MotionBgs => "https://motionbgs.com/",
            Self::DesktopHut => "https://www.desktophut.com/",
        }
    }
    fn botao(self) -> &'static str {
        match self {
            Self::MoeWalls => "id=\"moe-download\"",
            _ => "id=\"wf-download\"",
        }
    }
    fn download(self) -> &'static str {
        match self {
            Self::MoeWalls => "https://go.moewalls.com/download.php?video=",
            _ => "https://go.wallpaperwaifu.com/download.php?video=",
        }
    }
}

#[derive(Serialize)]
pub struct Item {
    pub pagina: String,
    pub titulo: String,
    pub miniatura: String,
    pub largura: i64,
    pub altura: i64,
}

fn get_texto(url: &str) -> Result<Option<String>, String> {
    match booru::agente().get(url).call() {
        Ok(mut r) => r.body_mut().read_to_string().map(Some).map_err(|e| format!("leitura: {e}")),
        // página além da última devolve 404: é fim de resultado, não erro
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(e) => Err(format!("{url}: {e}")),
    }
}

/// Valor de um atributo `nome="..."` no trecho.
fn atributo(trecho: &str, nome: &str) -> Option<String> {
    let chave = format!("{nome}=\"");
    let i = trecho.find(&chave)? + chave.len();
    let f = trecho[i..].find('"')?;
    Some(trecho[i..i + f].to_owned())
}

fn entidades(s: &str) -> String {
    let mut out = String::new();
    let mut resto = s;
    while let Some(i) = resto.find('&') {
        out.push_str(&resto[..i]);
        let depois = &resto[i..];
        let Some(f) = depois.find(';').filter(|&f| f <= 8) else {
            out.push('&');
            resto = &depois[1..];
            continue;
        };
        let ent = &depois[1..f];
        let c = match ent {
            "amp" => Some('&'),
            "quot" => Some('"'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            _ => ent.strip_prefix('#').and_then(|n| n.parse::<u32>().ok()).and_then(char::from_u32),
        };
        match c {
            Some(c) => out.push(c),
            None => out.push_str(&depois[..=f]),
        }
        resto = &depois[f + 1..];
    }
    out.push_str(resto);
    out
}

fn resolucao(trecho: &str) -> (i64, i64) {
    let Some(i) = trecho.find("resolutions-") else { return (0, 0) };
    let s = &trecho[i + "resolutions-".len()..];
    let fim = s.find(|c: char| !c.is_ascii_digit() && c != 'x').unwrap_or(s.len());
    match s[..fim].split_once('x') {
        Some((w, h)) => (w.parse().unwrap_or(0), h.parse().unwrap_or(0)),
        None => (0, 0),
    }
}

fn item_de(site: Site, trecho: &str) -> Option<Item> {
    // o primeiro link do cartão que aponta pro site e não é de resolução, categoria ou tag é o do vídeo
    let pagina = trecho
        .match_indices("href=\"")
        .filter_map(|(i, _)| atributo(&trecho[i..], "href"))
        .find(|h| {
            h.starts_with(site.base()) && !["/resolution/", "/category/", "/tag/"].iter().any(|x| h.contains(x))
        })?;
    let miniatura = trecho
        .match_indices("src=\"")
        .filter_map(|(i, _)| atributo(&trecho[i..], "src"))
        .find(|s| s.contains("-thumb") && s.starts_with(site.base()))?;
    let titulo = atributo(trecho, "title").map(|t| entidades(&t)).unwrap_or_default();
    let (largura, altura) = resolucao(trecho);
    Some(Item { pagina, titulo, miniatura, largura, altura })
}

/// `retrato` pede vídeo em pé onde o site separa (só o DesktopHut, com `type=mobile`).
pub fn buscar(site: Site, q: &str, pagina: u32, retrato: bool) -> Result<(Vec<Item>, bool), String> {
    let q = booru::codificar(q.trim());
    let url = match site {
        Site::MoeWalls | Site::Waifu if pagina > 1 => format!("{}page/{pagina}/?s={q}", site.base()),
        Site::MoeWalls | Site::Waifu => format!("{}?s={q}", site.base()),
        Site::MotionBgs => format!("{}search?q={q}&page={pagina}", site.base()),
        Site::DesktopHut => {
            let tipo = if retrato { "type=mobile&" } else { "" };
            format!("{}search/{}?{tipo}page={pagina}", site.base(), q.replace('+', "%20"))
        }
    };
    let Some(html) = get_texto(&url)? else { return Ok((Vec::new(), false)) };
    let itens: Vec<Item> = match site {
        Site::MoeWalls | Site::Waifu => html
            .split("<article")
            .skip(1)
            .filter_map(|c| item_de(site, &c[..c.find("</article>").unwrap_or(c.len())]))
            .collect(),
        Site::MotionBgs => html
            .split("<a title=\"")
            .skip(1)
            .filter_map(|c| item_motionbgs(&c[..c.find("</a>").unwrap_or(c.len())]))
            .collect(),
        Site::DesktopHut => html
            .split("<a href=\"")
            .skip(1)
            .filter(|c| c[..c.find('>').unwrap_or(0)].contains("class=\"wallpaper-card\""))
            .filter_map(|c| item_desktophut(&c[..c.find("</a>").unwrap_or(c.len())]))
            .collect(),
    };
    let proxima = match site {
        Site::MoeWalls | Site::Waifu => format!("page/{}/", pagina + 1),
        _ => format!("page={}", pagina + 1),
    };
    Ok((itens, html.contains(&proxima)))
}

/// Cartão do MotionBGs: `<a title="Nome live wallpaper" href=/slug> ... srcset=/i/c/364x205/media/<id>/<slug>.jpg`.
fn item_motionbgs(trecho: &str) -> Option<Item> {
    let titulo = trecho[..trecho.find('"')?].to_owned();
    let resto = trecho[titulo.len()..].strip_prefix("\" href=/")?;
    let slug: String = resto.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    if slug.is_empty() {
        return None;
    }
    let mini = trecho
        .match_indices("srcset=/i/c/364x205/")
        .map(|(i, _)| &trecho[i + "srcset=".len()..])
        .map(|s| &s[..s.find([' ', '>']).unwrap_or(s.len())])
        .find(|s| s.ends_with(".jpg"))?;
    let titulo = entidades(&titulo).replace(" live wallpaper", "").replace(" animated wallpaper", "");
    // o download HD é sempre 1920x1080
    Some(Item { pagina: format!("https://motionbgs.com/{slug}"), titulo, miniatura: format!("https://motionbgs.com{mini}"), largura: 1920, altura: 1080 })
}

/// Cartão do DesktopHut: `<a href="/Slug" class="wallpaper-card"> <img src="...thumb..."> ... badge-res">WxH ... card-title">Nome`.
fn item_desktophut(trecho: &str) -> Option<Item> {
    let href = &trecho[..trecho.find('"')?];
    let slug = href.trim_start_matches('/');
    if slug.is_empty() || !slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return None;
    }
    let miniatura = atributo(trecho, "src").filter(|s| s.starts_with("https://www.desktophut.com/images/"))?;
    let dentro = |marca: &str| {
        let i = trecho.find(marca)? + marca.len();
        Some(trecho[i..i + trecho[i..].find('<')?].trim().to_owned())
    };
    let (largura, altura) = dentro("badge-res\">")
        .and_then(|r| r.split_once('x').map(|(w, h)| (w.parse().unwrap_or(0), h.parse().unwrap_or(0))))
        .unwrap_or((0, 0));
    let titulo = dentro("card-title\">").map(|t| entidades(&t)).unwrap_or_else(|| slug.replace('-', " "));
    Some(Item { pagina: format!("https://www.desktophut.com/{slug}"), titulo, miniatura, largura, altura })
}

/// Nome do arquivo a partir do endereço da página: o último trecho, só letra, número e hífen.
fn slug(pagina: &str) -> String {
    let ultimo = pagina.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    let limpo: String = ultimo
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    let limpo = limpo.trim_matches('-').to_owned();
    if limpo.is_empty() { "video".into() } else { limpo.chars().take(90).collect() }
}

/// Baixa o vídeo da página indicada pra `Animados\<site>\` e devolve o caminho.
pub fn baixar(site: Site, pagina: &str) -> Result<String, String> {
    if !pagina.starts_with(site.base()) || pagina.contains("..") || pagina.contains('?') {
        return Err("endereço fora do site".into());
    }
    let destino = dados::dir_animados(site.nome())?.join(format!("{}.mp4", slug(pagina)));
    if destino.exists() {
        return Ok(destino.to_string_lossy().into_owned());
    }
    let html = get_texto(pagina)?.ok_or("página do vídeo não existe mais")?;
    let endereco = match site {
        Site::MoeWalls | Site::Waifu => {
            let i = html.find(site.botao()).ok_or("a página não tem o botão de baixar")?;
            let ini = html[..i].rfind('<').unwrap_or(i);
            let fim = html[i..].find('>').map(|f| i + f).unwrap_or(html.len());
            let token = atributo(&html[ini..fim], "data-url").ok_or("botão de baixar sem token")?;
            if token.is_empty() || !token.chars().all(|c| c.is_ascii_alphanumeric() || "%+/=_-".contains(c)) {
                return Err("token de download estranho".into());
            }
            format!("{}{token}", site.download())
        }
        Site::MotionBgs => {
            let i = html.find("href=/dl/hd/").ok_or("a página não tem o link de baixar")? + "href=/dl/hd/".len();
            let id: String = html[i..].chars().take_while(char::is_ascii_digit).collect();
            if id.is_empty() {
                return Err("link de baixar sem número".into());
            }
            format!("https://motionbgs.com/dl/hd/{id}/")
        }
        Site::DesktopHut => {
            let marca = "href=\"https://media.desktophut.com/files/";
            let i = html.find(marca).ok_or("a página não tem o link do vídeo")? + "href=\"".len();
            let url = &html[i..i + html[i..].find('"').ok_or("link do vídeo quebrado")?];
            if url.contains("..") || !(url.ends_with(".mp4") || url.ends_with(".webm")) {
                return Err("link do vídeo estranho".into());
            }
            url.to_owned()
        }
    };
    // sem Referer da página do vídeo o WallpaperWaifu redireciona pra uma página de erro (testado em 06/12/2026)
    let mut r = booru::agente()
        .get(&endereco)
        .header("Referer", pagina)
        .call()
        .map_err(|e| format!("download: {e}"))?;
    let tipo = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_owned();
    if tipo.starts_with("text/") {
        return Err(format!("o site devolveu uma página em vez do vídeo ({tipo})"));
    }
    let tmp = destino.with_extension("parcial");
    let bytes = {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
        io::copy(&mut r.body_mut().with_config().limit(1 << 30).reader(), &mut f)
            .map_err(|e| format!("download: {e}"))?
    };
    if bytes < 100_000 {
        let _ = fs::remove_file(&tmp);
        return Err(format!("download veio com {bytes} bytes, não é vídeo"));
    }
    fs::rename(&tmp, &destino).map_err(|e| format!("{}: {e}", destino.display()))?;
    Ok(destino.to_string_lossy().into_owned())
}
