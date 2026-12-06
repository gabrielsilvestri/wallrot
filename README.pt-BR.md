# wallrot: um wallpaper diferente em cada monitor, no Windows

**O wallrot é um gerenciador de wallpapers gratuito e de código aberto para Windows 11: põe um wallpaper diferente em cada monitor, respeita tela em pé e deitada, faz rodízio só das imagens que você escolhe e toca wallpaper animado em vídeo pelo Lively.** É um executável Rust de 1,2 MB que não fica rodando em segundo plano com imagem parada: uma tarefa agendada chama, ele troca os wallpapers em milissegundos e fecha.

[English](README.md) · [Baixar](https://github.com/gabrielsilvestri/wallrot/releases/latest)

![Janela do wallrot: três monitores (em pé, deitado, em pé) com um preset, o selo de rodízio em cada monitor e a galeria embaixo](docs/janela.png)

## O que ele faz

- **Wallpaper por monitor.** Cada monitor tem a própria imagem, o próprio rodízio ou o próprio vídeo. Funciona com monitores de formatos diferentes, como um 2560×1440 deitado entre dois 1080×1920 em pé.
- **Tela em pé e deitada.** A galeria só mostra imagens que servem no monitor escolhido (mesma orientação e pelo menos metade da resolução).
- **Rodízio que você monta.** Marque as imagens de um monitor ou use uma pasta inteira. Nada gira sem você montar. O rodízio passa por todas antes de repetir e nunca sorteia a imagem que já está na tela.
- **Presets.** Salve a configuração dos monitores ("Trabalho", "Noite", "Foco") e troque com um clique.
- **Wallpaper animado.** MP4 e WebM em qualquer monitor, tocados pelo [Lively Wallpaper](https://github.com/rocksdanister/lively). O wallrot abre o Lively só quando o preset ativo tem vídeo e fecha quando não tem.
- **Busca e download na janela.** Arte de anime e ilustração do Danbooru, do yande.re e do Gelbooru por tag, cenas de animação do Sakugabooru, e wallpapers animados do MoeWalls, WallpaperWaifu, MotionBGs e DesktopHut numa busca só, com vídeo em pé quando o monitor está em pé.
- **Desfazer em toda mudança**, atalhos (1, 2, 3 escolhem o monitor; Esc cancela) e a janela fecha o servidor sozinha quando você fecha ela.

![Montando o rodízio de um monitor em pé: imagens marcadas, contador e o botão Salvar rodízio](docs/rodizio.png)

## Instalar

Precisa de Windows 11 64 bits (Windows 10 deve funcionar, mas não foi testado) e Chrome ou Edge pra janela. O Lively só se quiser vídeo.

1. Baixe o `wallrot-windows-x64.zip` da [última versão](https://github.com/gabrielsilvestri/wallrot/releases/latest) e descompacte numa pasta fixa, como `C:\Ferramentas\wallrot`. O programa guarda a configuração nessa pasta.
2. Nessa pasta, rode:

   ```powershell
   powershell -ExecutionPolicy Bypass -File install.ps1             # rodízio a cada 12 horas
   powershell -ExecutionPolicy Bypass -File install.ps1 -Hours 6    # ou outro intervalo
   powershell -ExecutionPolicy Bypass -File install.ps1 -WithLively # instala o Lively junto
   ```

3. Abra o **wallrot** pelo menu Iniciar.

Na primeira vez ele usa a sua pasta `Imagens`. Mais pastas entram pelo **+ Pasta** na janela. O `uninstall.ps1` tira as tarefas e o atalho e não mexe nas suas imagens.

O executável não tem assinatura digital, então o SmartScreen do Windows pode avisar na primeira vez. Dá pra compilar você mesmo: `powershell -File build.ps1` (Rust 1.85 ou mais novo).

## wallrot, Wallpaper Engine, Lively e o slideshow do Windows

O Wallpaper Engine é pago (na Steam) e tem a maior biblioteca, com o Workshop e wallpapers interativos; o wallrot não tenta substituir isso. O slideshow do Windows usa uma pasta só pra todos os monitores e não escolhe imagem pela orientação da tela. O wallrot é pra quem usa mais imagem parada, tem monitores de formatos diferentes e quer rodízio e preset por monitor sem programa ocupando memória. Pra vídeo ele usa o Lively, que é gratuito e aberto.

Medido no Windows 11 com RTX 4070 SUPER: com imagem parada, nenhum processo fica aberto; um vídeo 1080p custa cerca de 416 MB de RAM e 0,4% de CPU; três vídeos, cerca de 812 MB e 1%.

O Gelbooru é novo e ainda não foi testado contra o site. Se ele pedir chave, a linha `&api_key=...&user_id=...` das configurações da sua conta vai num arquivo `gelbooru.txt` ao lado do `wallrot.exe`. No Sakugabooru a busca precisa da tag completa, como `sousou_no_frieren`, e a maioria dos clipes tem cerca de 480p.

## Licença

[MIT](LICENSE). O Lively Wallpaper é um programa à parte (GPLv3), chamado pela linha de comando e não incluído aqui.
