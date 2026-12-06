// Tudo que fala com o Windows: monitores, trocar e ler o wallpaper, miniatura pelo cache do Explorer.

use std::collections::hash_map::DefaultHasher;
use std::ffi::c_void;
use std::hash::{Hash, Hasher};
use std::path::Path;

use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::core::{HSTRING, PCWSTR};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Orientacao {
    Retrato,
    Paisagem,
}

impl Orientacao {
    pub fn de(largura: i64, altura: i64) -> Self {
        if altura > largura { Self::Retrato } else { Self::Paisagem }
    }
    pub fn nome(self) -> &'static str {
        match self {
            Self::Retrato => "retrato",
            Self::Paisagem => "paisagem",
        }
    }
}

pub struct Monitor {
    pub id: String,
    pub x: i64,
    pub y: i64,
    pub largura: i64,
    pub altura: i64,
}

impl Monitor {
    pub fn orientacao(&self) -> Orientacao {
        Orientacao::de(self.largura, self.altura)
    }
}

/// Liga o COM nesta thread. Cada thread que chama as funções abaixo precisa disso antes.
pub fn iniciar_com() -> Result<(), String> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().map_err(|e| format!("CoInitializeEx: {e}")) }
}

fn desktop() -> Result<IDesktopWallpaper, String> {
    unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).map_err(|e| format!("IDesktopWallpaper: {e}")) }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Monitores ligados, da esquerda pra direita (é a numeração que a interface mostra).
pub fn monitores() -> Result<Vec<Monitor>, String> {
    let dw = desktop()?;
    let mut lista = Vec::new();
    unsafe {
        let total = dw.GetMonitorDevicePathCount().map_err(|e| format!("GetMonitorDevicePathCount: {e}"))?;
        for i in 0..total {
            let Ok(p) = dw.GetMonitorDevicePathAt(i) else { continue };
            let id = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            let w = wide(&id);
            // monitor desligado continua na lista, mas não tem retângulo
            let Ok(r) = dw.GetMonitorRECT(PCWSTR(w.as_ptr())) else { continue };
            lista.push(Monitor {
                id,
                x: r.left as i64,
                y: r.top as i64,
                largura: (r.right - r.left) as i64,
                altura: (r.bottom - r.top) as i64,
            });
        }
    }
    if lista.is_empty() {
        return Err("nenhum monitor ativo".into());
    }
    lista.sort_by_key(|m| (m.x, m.y));
    Ok(lista)
}

pub fn trocar(monitor_id: &str, arquivo: &str) -> Result<(), String> {
    let dw = desktop()?;
    let w = wide(monitor_id);
    unsafe {
        dw.SetPosition(DWPOS_FILL).map_err(|e| format!("SetPosition: {e}"))?;
        dw.SetWallpaper(PCWSTR(w.as_ptr()), &HSTRING::from(arquivo)).map_err(|e| format!("SetWallpaper: {e}"))
    }
}

/// Seletor de pasta do Windows, preso à janela da frente (a do app) pra não abrir atrás dela.
/// `None` quando a pessoa cancela.
pub fn escolher_pasta() -> Result<Option<String>, String> {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    unsafe {
        let d: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).map_err(|e| format!("IFileOpenDialog: {e}"))?;
        let op = d.GetOptions().map_err(|e| format!("GetOptions: {e}"))?;
        d.SetOptions(op | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).map_err(|e| format!("SetOptions: {e}"))?;
        let _ = d.SetTitle(&HSTRING::from("Escolha uma pasta de imagens"));
        let dono = GetForegroundWindow();
        if d.Show(Some(dono)).is_err() {
            return Ok(None); // cancelar volta como erro (ERROR_CANCELLED)
        }
        let item = d.GetResult().map_err(|e| format!("GetResult: {e}"))?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(|e| format!("GetDisplayName: {e}"))?;
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        Ok(if s.is_empty() { None } else { Some(s) })
    }
}

pub fn atual(monitor_id: &str) -> String {
    let Ok(dw) = desktop() else { return String::new() };
    let w = wide(monitor_id);
    unsafe {
        match dw.GetWallpaper(PCWSTR(w.as_ptr())) {
            Ok(p) => {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as _));
                s
            }
            Err(_) => String::new(),
        }
    }
}

/// Miniatura em JPEG, guardada em disco: o Explorer dá o bitmap (cache de miniaturas dele),
/// o WIC comprime, e a segunda vez sai direto do arquivo.
pub fn miniatura_jpg(arquivo: &str, lado: i32, cache: &Path) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(arquivo).map_err(|e| format!("{arquivo}: {e}"))?;
    let mut h = DefaultHasher::new();
    (arquivo.to_lowercase(), meta.len(), meta.modified().ok(), lado).hash(&mut h);
    let destino = cache.join(format!("{:016x}.jpg", h.finish()));
    if let Ok(b) = std::fs::read(&destino) {
        return Ok(b);
    }
    let _ = std::fs::create_dir_all(cache);
    unsafe {
        let fab: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(arquivo), None).map_err(|e| format!("shell item: {e}"))?;
        let hbm = fab
            .GetImage(SIZE { cx: lado, cy: lado }, SIIGBF_RESIZETOFIT)
            .map_err(|e| format!("GetImage: {e}"))?;
        let r = jpg_em_memoria(hbm);
        let _ = DeleteObject(hbm.into());
        let bytes = r?;
        // o antivírus às vezes segura o arquivo recém-escrito: falhar no cache não falha a miniatura
        let _ = std::fs::write(&destino, &bytes);
        Ok(bytes)
    }
}

unsafe fn jpg_em_memoria(hbm: HBITMAP) -> Result<Vec<u8>, String> {
    fn e(o: &'static str) -> impl Fn(windows::core::Error) -> String { move |err| format!("{o}: {err}") }
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).map_err(e("WIC"))?;
        let bmp = wic
            .CreateBitmapFromHBITMAP(hbm, HPALETTE::default(), WICBitmapIgnoreAlpha)
            .map_err(e("CreateBitmapFromHBITMAP"))?;
        let conv = wic.CreateFormatConverter().map_err(e("CreateFormatConverter"))?;
        conv.Initialize(&bmp, &GUID_WICPixelFormat24bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)
            .map_err(e("converter"))?;
        let (mut w, mut h) = (0u32, 0u32);
        conv.GetSize(&mut w, &mut h).map_err(e("GetSize"))?;
        let stream: IStream = SHCreateMemStream(None).ok_or("SHCreateMemStream")?;
        let enc = wic.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null()).map_err(e("CreateEncoder"))?;
        enc.Initialize(&stream, WICBitmapEncoderNoCache).map_err(e("encoder"))?;
        let mut frame = None;
        let mut props = None;
        enc.CreateNewFrame(&mut frame, &mut props).map_err(e("CreateNewFrame"))?;
        let frame = frame.ok_or("sem frame")?;
        frame.Initialize(props.as_ref()).map_err(e("frame"))?;
        frame.SetSize(w, h).map_err(e("SetSize"))?;
        let mut fmt = GUID_WICPixelFormat24bppBGR;
        frame.SetPixelFormat(&mut fmt).map_err(e("SetPixelFormat"))?;
        frame.WriteSource(&conv, std::ptr::null()).map_err(e("WriteSource"))?;
        frame.Commit().map_err(e("frame commit"))?;
        enc.Commit().map_err(e("commit"))?;
        let mut fim = 0u64;
        stream.Seek(0, STREAM_SEEK_END, Some(&mut fim)).map_err(e("Seek"))?;
        stream.Seek(0, STREAM_SEEK_SET, None).map_err(e("Seek"))?;
        let mut bytes = vec![0u8; fim as usize];
        let mut lidos = 0u32;
        stream.Read(bytes.as_mut_ptr() as *mut c_void, fim as u32, Some(&mut lidos)).ok().map_err(e("Read"))?;
        bytes.truncate(lidos as usize);
        Ok(bytes)
    }
}
