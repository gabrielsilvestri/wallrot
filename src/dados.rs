// Configuração (pastas.txt, presets.json), acervo de imagens e o sorteio sem repetição.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs, process};

use serde::{Deserialize, Serialize};

use crate::lively;
use crate::wall::{self, Monitor, Orientacao};

const EXTENSOES: [&str; 5] = ["jpg", "jpeg", "png", "bmp", "webp"];
const EXT_VIDEO: [&str; 2] = ["mp4", "webm"];

pub fn dir_exe() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn dir_estado() -> PathBuf {
    let base = env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(env::temp_dir);
    let d = base.join("wallrot");
    let _ = fs::create_dir_all(&d);
    d
}

// ---------- pastas ----------

pub fn pastas() -> Result<Vec<PathBuf>, String> {
    let config = dir_exe().join("pastas.txt");
    if !config.exists() {
        // primeira vez: começa pela pasta Imagens do usuário
        let imagens = env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Pictures")).unwrap_or_default();
        gravar_pastas(&[imagens])?;
    }
    let texto = fs::read_to_string(&config).map_err(|e| format!("{}: {e}", config.display()))?;
    Ok(texto
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(PathBuf::from)
        .collect())
}

fn gravar_pastas(ps: &[PathBuf]) -> Result<(), String> {
    let config = dir_exe().join("pastas.txt");
    let mut texto = String::from("# uma pasta por linha. as subpastas entram junto.\n");
    texto.extend(ps.iter().map(|p| format!("{}\n", p.display())));
    fs::write(&config, texto).map_err(|e| format!("{}: {e}", config.display()))
}

/// Põe uma pasta no acervo. Pasta que já está (ou que fica dentro de uma que já está) não duplica.
pub fn adicionar_pasta(nova: &str) -> Result<(), String> {
    let nova = PathBuf::from(nova.trim().trim_end_matches('\\'));
    if !nova.is_dir() {
        return Err(format!("{} não é uma pasta", nova.display()));
    }
    let mut ps = pastas()?;
    if dentro_do_acervo(&format!("{}\\x", nova.display())) {
        return Err("essa pasta já está no acervo".into());
    }
    ps.push(nova);
    gravar_pastas(&ps)
}

/// Tira uma pasta do acervo (só da lista: os arquivos ficam no disco). A última não sai.
pub fn remover_pasta(alvo: &str) -> Result<(), String> {
    let mut ps = pastas()?;
    let antes = ps.len();
    ps.retain(|p| !p.to_string_lossy().eq_ignore_ascii_case(alvo.trim_end_matches('\\')));
    if ps.len() == antes {
        return Err("essa pasta não está no acervo".into());
    }
    if ps.is_empty() {
        return Err("precisa sobrar pelo menos uma pasta".into());
    }
    gravar_pastas(&ps)
}

/// A primeira pasta do acervo que se chama Wallpapers (ou a primeira pasta).
fn pasta_principal() -> Result<PathBuf, String> {
    let ps = pastas()?;
    ps.iter()
        .find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Wallpapers")))
        .or(ps.first())
        .cloned()
        .ok_or_else(|| "pastas.txt vazio".into())
}

fn criar(d: PathBuf) -> Result<PathBuf, String> {
    fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    Ok(d)
}

/// Onde caem as imagens baixadas: dentro do acervo, pra entrarem no rodízio sozinhas.
pub fn dir_baixados(fonte: &str) -> Result<PathBuf, String> {
    criar(pasta_principal()?.join("Baixados").join(fonte))
}

/// Onde caem os vídeos baixados.
pub fn dir_animados(fonte: &str) -> Result<PathBuf, String> {
    criar(pasta_principal()?.join("Animados").join(fonte))
}

pub fn eh_video(caminho: &str) -> bool {
    Path::new(caminho)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXT_VIDEO.contains(&e.to_ascii_lowercase().as_str()))
}

/// Um caminho só pode ser lido pela interface se estiver dentro das pastas do acervo.
pub fn dentro_do_acervo(caminho: &str) -> bool {
    let Ok(ps) = pastas() else { return false };
    let c = caminho.to_lowercase().replace('/', "\\");
    if c.contains("..") {
        return false;
    }
    ps.iter().any(|p| {
        let mut base = p.to_string_lossy().to_lowercase();
        if !base.ends_with('\\') {
            base.push('\\');
        }
        c.starts_with(&base)
    })
}

// ---------- acervo ----------

#[derive(Serialize, Clone)]
pub struct Imagem {
    pub caminho: String,
    pub pasta: String,
    pub largura: i64,
    pub altura: i64,
}

impl Imagem {
    pub fn orientacao(&self) -> Orientacao {
        Orientacao::de(self.largura, self.altura)
    }
    /// A imagem serve no monitor se tem a mesma orientação e pelo menos metade da resolução.
    pub fn serve(&self, m: &Monitor) -> bool {
        self.orientacao() == m.orientacao() && self.largura * 2 >= m.largura && self.altura * 2 >= m.altura
    }
}

fn varrer(dir: &Path, ext: &[&str], saida: &mut Vec<PathBuf>) {
    let Ok(itens) = fs::read_dir(dir) else { return };
    for item in itens.flatten() {
        let caminho = item.path();
        if caminho.is_dir() {
            varrer(&caminho, ext, saida);
        } else if caminho
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| ext.contains(&e.to_ascii_lowercase().as_str()))
        {
            saida.push(caminho);
        }
    }
}

#[derive(Serialize)]
pub struct Video {
    pub caminho: String,
    pub pasta: String,
}

/// Os vídeos (mp4, webm) que estão dentro das pastas do acervo.
pub fn videos() -> Result<Vec<Video>, String> {
    let mut arquivos = Vec::new();
    for p in pastas()? {
        varrer(&p, &EXT_VIDEO, &mut arquivos);
    }
    let mut lista: Vec<Video> = arquivos
        .into_iter()
        .map(|p| Video {
            pasta: p.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
            caminho: p.to_string_lossy().into_owned(),
        })
        .collect();
    lista.sort_by(|a, b| a.caminho.to_lowercase().cmp(&b.caminho.to_lowercase()));
    Ok(lista)
}

pub fn acervo() -> Result<Vec<Imagem>, String> {
    let mut arquivos = Vec::new();
    for p in pastas()? {
        varrer(&p, &EXTENSOES, &mut arquivos);
    }
    let mut lista: Vec<Imagem> = arquivos
        .into_iter()
        .filter_map(|p| {
            let t = imagesize::size(&p).ok()?;
            Some(Imagem {
                pasta: p.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
                caminho: p.to_string_lossy().into_owned(),
                largura: t.width as i64,
                altura: t.height as i64,
            })
        })
        .collect();
    lista.sort_by(|a, b| a.caminho.to_lowercase().cmp(&b.caminho.to_lowercase()));
    Ok(lista)
}

// ---------- presets ----------

/// O que cada monitor faz dentro de um preset.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum Slot {
    /// nada muda: fica o que está no monitor. O antigo "auto" (rodízio de todo o acervo) virou isto:
    /// nada gira sem a pessoa ter montado o rodízio.
    #[serde(alias = "auto")]
    Parado,
    /// rodízio de uma pasta (com as subpastas)
    Pasta { pasta: String },
    /// rodízio das imagens marcadas na janela
    Lista { arquivos: Vec<String> },
    /// imagem parada
    Fixa { arquivo: String },
    /// vídeo tocado pelo Lively (a imagem do Windows fica parada por baixo)
    Video { arquivo: String },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Preset {
    pub nome: String,
    #[serde(default)]
    pub monitores: BTreeMap<String, Slot>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Presets {
    pub ativo: String,
    pub presets: Vec<Preset>,
}

impl Presets {
    fn arquivo() -> PathBuf {
        dir_exe().join("presets.json")
    }

    pub fn carregar() -> Self {
        let lido: Option<Presets> =
            fs::read_to_string(Self::arquivo()).ok().and_then(|t| serde_json::from_str(&t).ok());
        let mut p = lido.unwrap_or(Presets { ativo: String::new(), presets: Vec::new() });
        if p.presets.is_empty() {
            p.presets.push(Preset { nome: "Meu preset".into(), monitores: BTreeMap::new() });
        }
        if !p.presets.iter().any(|x| x.nome == p.ativo) {
            p.ativo = p.presets[0].nome.clone();
        }
        p
    }

    pub fn gravar(&self) -> Result<(), String> {
        let texto = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let destino = Self::arquivo();
        let tmp = destino.with_extension("json.tmp");
        fs::write(&tmp, texto).map_err(|e| format!("{}: {e}", tmp.display()))?;
        fs::rename(&tmp, &destino).map_err(|e| format!("{}: {e}", destino.display()))
    }

    pub fn ativo_mut(&mut self) -> &mut Preset {
        let nome = self.ativo.clone();
        self.presets.iter_mut().find(|p| p.nome == nome).expect("ativo existe")
    }

    pub fn ativo(&self) -> &Preset {
        self.presets.iter().find(|p| p.nome == self.ativo).expect("ativo existe")
    }

    pub fn slot(&self, monitor_id: &str) -> Slot {
        self.ativo().monitores.get(monitor_id).cloned().unwrap_or(Slot::Parado)
    }
}

// ---------- sorteio ----------

struct Rng(u64);

impl Rng {
    fn novo() -> Self {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        Self((nanos ^ ((process::id() as u64) << 32)) | 1)
    }
    fn abaixo_de(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// O que já passou em cada rodízio, pra não repetir antes de dar a volta.
/// A chave é o rodízio ("auto-retrato", "pasta:<caminho>-paisagem"), não o monitor.
struct Vistos(HashMap<String, HashSet<String>>);

impl Vistos {
    fn arquivo() -> PathBuf {
        dir_estado().join("vistos.json")
    }
    fn carregar() -> Self {
        Self(fs::read_to_string(Self::arquivo()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
    }
    fn gravar(&self) {
        if let Ok(t) = serde_json::to_string(&self.0) {
            let _ = fs::write(Self::arquivo(), t);
        }
    }
}

fn chave_rodizio(slot: &Slot, ori: Orientacao) -> String {
    match slot {
        Slot::Pasta { pasta } => format!("pasta:{}-{}", pasta.to_lowercase(), ori.nome()),
        Slot::Lista { arquivos } => {
            // a lista é identificada pelo conteúdo: editar a lista recomeça a volta
            let mut h: u64 = 1469598103934665603;
            for a in arquivos {
                for b in a.to_lowercase().bytes() {
                    h = (h ^ b as u64).wrapping_mul(1099511628211);
                }
            }
            format!("lista:{h:016x}")
        }
        _ => format!("auto-{}", ori.nome()),
    }
}

fn candidatos<'a>(slot: &Slot, m: &Monitor, acervo: &'a [Imagem]) -> Vec<&'a Imagem> {
    if let Slot::Lista { arquivos } = slot {
        // ele escolheu: não filtra por orientação, só tira o que sumiu do disco
        let quer: HashSet<String> = arquivos.iter().map(|a| a.to_lowercase()).collect();
        return acervo.iter().filter(|i| quer.contains(&i.caminho.to_lowercase())).collect();
    }
    let prefixo = match slot {
        Slot::Pasta { pasta } => {
            let mut p = pasta.to_lowercase();
            if !p.ends_with('\\') {
                p.push('\\');
            }
            Some(p)
        }
        _ => None,
    };
    acervo
        .iter()
        .filter(|i| i.serve(m))
        .filter(|i| prefixo.as_ref().is_none_or(|p| i.caminho.to_lowercase().starts_with(p)))
        .collect()
}

pub struct Troca {
    pub monitor: usize,
    pub arquivo: String,
}

/// Avança os monitores indicados (ou todos) conforme o preset ativo.
/// Monitor com imagem fixa só muda se `forcar_fixa` (é o caso de ativar um preset).
pub fn avancar(
    presets: &Presets,
    so_monitor: Option<&str>,
    forcar_fixa: bool,
) -> Result<Vec<Troca>, String> {
    let monitores = wall::monitores()?;
    let acervo = acervo()?;
    let mut vistos = Vistos::carregar();
    let mut rng = Rng::novo();
    let mut desta_vez: HashSet<String> = HashSet::new();
    let mut trocas = Vec::new();

    // o que já está nos monitores que não vão mudar não deve se repetir nos outros
    for m in &monitores {
        if so_monitor.is_some_and(|id| id != m.id) {
            desta_vez.insert(wall::atual(&m.id).to_lowercase());
        }
    }

    for (n, m) in monitores.iter().enumerate() {
        if so_monitor.is_some_and(|id| id != m.id) {
            continue;
        }
        let slot = presets.slot(&m.id);
        match &slot {
            Slot::Fixa { arquivo } if Path::new(arquivo).exists() => {
                if forcar_fixa || so_monitor.is_some() {
                    wall::trocar(&m.id, arquivo)?;
                    trocas.push(Troca { monitor: n, arquivo: arquivo.clone() });
                }
                continue;
            }
            // parado, vídeo, ou fixa cujo arquivo sumiu: a imagem do Windows fica como está
            Slot::Parado | Slot::Fixa { .. } | Slot::Video { .. } => continue,
            Slot::Pasta { .. } | Slot::Lista { .. } => {}
        }
        let servem = candidatos(&slot, m, &acervo);
        if servem.is_empty() {
            continue;
        }
        let chave = chave_rodizio(&slot, m.orientacao());
        let v = vistos.0.entry(chave).or_default();
        let livre = |i: &&Imagem| !desta_vez.contains(&i.caminho.to_lowercase());
        let mut fila: Vec<&Imagem> = servem.iter().copied().filter(|i| !v.contains(&i.caminho)).filter(livre).collect();
        if fila.is_empty() {
            // a volta acabou só pra este rodízio: limpa os vistos dele e recomeça
            v.retain(|c| !servem.iter().any(|i| &i.caminho == c));
            fila = servem.iter().copied().filter(livre).collect();
        }
        if fila.is_empty() {
            fila = servem.clone();
        }
        // a que já está na tela nunca é sorteada de novo (a volta recomeçada podia cair nela e
        // parecer que o botão não fez nada), salvo quando é a única opção
        let na_tela = wall::atual(&m.id).to_lowercase();
        let outra = |i: &&Imagem| i.caminho.to_lowercase() != na_tela;
        if !fila.iter().any(outra) {
            fila = servem.iter().copied().filter(livre).filter(outra).collect();
            if fila.is_empty() {
                fila = servem.iter().copied().filter(outra).collect();
            }
            if fila.is_empty() {
                fila = servem.clone();
            }
        } else {
            fila.retain(outra);
        }
        let escolhida = fila[rng.abaixo_de(fila.len())];
        wall::trocar(&m.id, &escolhida.caminho)?;
        v.insert(escolhida.caminho.clone());
        desta_vez.insert(escolhida.caminho.to_lowercase());
        trocas.push(Troca { monitor: n, arquivo: escolhida.caminho.clone() });
    }
    vistos.gravar();
    sincronizar_videos(presets, &monitores, so_monitor, forcar_fixa)?;
    Ok(trocas)
}

/// Os monitores do preset ativo que tocam vídeo, com o arquivo (só os que ainda existem).
pub fn videos_do_preset<'a>(presets: &Presets, monitores: &'a [Monitor]) -> Vec<(&'a Monitor, String)> {
    monitores
        .iter()
        .filter_map(|m| match presets.slot(&m.id) {
            Slot::Video { arquivo } if Path::new(&arquivo).exists() => Some((m, arquivo)),
            _ => None,
        })
        .collect()
}

/// Deixa o Lively de acordo com o preset ativo. Sem vídeo no preset, ele fecha.
/// Com vídeo, ele abre se estiver fechado e recebe tudo de novo; aberto, só o monitor mexido
/// (ou todos, se `forcar`) recebe comando. A tarefa de 12 h cai no caso "aberto e nada mexido".
pub fn sincronizar_videos(
    presets: &Presets,
    monitores: &[Monitor],
    so_monitor: Option<&str>,
    forcar: bool,
) -> Result<(), String> {
    let videos = videos_do_preset(presets, monitores);
    if videos.is_empty() {
        if lively::desligar() {
            // o player sai da frente; repor a imagem força o Windows a redesenhar o fundo
            for m in monitores {
                let atual = wall::atual(&m.id);
                if !atual.is_empty() {
                    let _ = wall::trocar(&m.id, &atual);
                }
            }
        }
        return Ok(());
    }
    let estava = lively::rodando();
    lively::garantir()?;
    for m in monitores {
        if !(forcar || !estava || so_monitor == Some(m.id.as_str())) {
            continue;
        }
        match videos.iter().find(|(v, _)| v.id == m.id) {
            Some((_, arquivo)) => lively::tocar(m, arquivo)?,
            None => {
                lively::parar(m);
                let atual = wall::atual(&m.id);
                if !atual.is_empty() {
                    let _ = wall::trocar(&m.id, &atual);
                }
            }
        }
    }
    Ok(())
}
