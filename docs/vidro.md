# Vidro: o que já sabemos

Pesquisa de 2026-12-26. Os custos abaixo são os relatados pelos autores, não medidos aqui.

**Borda curva (feita, desligada de fábrica):** [`lente.rs`](../src-tauri/src/lente.rs), em Configurações > Tema.

**Base (feita):** `HostBackdropBrush` do Windows por baixo do WebView2 transparente. Borra o que está atrás de verdade.

## Decisões

- Nenhuma lib web enxerga atrás da janela. CSS puro faz a borda clara e o brilho.
- `Windows.UI.Composition` não faz distorção (a Microsoft marca o `DisplacementMapEffect` como não suportado ali).
- **Como é feita.** O DWM entrega a imagem viva das janelas e da área de trabalho, a mesma das miniaturas do Alt + Tab. Por tela, uma
  captura dessa imagem (`GraphicsCaptureItem::CreateFromVisual`) vai para uma textura nossa quando ela muda, e um shader
  ([`lente.hlsl`](../src-tauri/src/lente.hlsl)) desenha só a faixa da borda de cada peça. O miolo é o vidro comum.
  Captura-se um desenho nosso, não a tela: nada muda em print ou gravação, e não há moldura amarela.
- **São duas imagens por tela**, a da área de trabalho e a dos programas. Papel de parede vivo muda a cada quadro, e remontar os
  programas junto custava um terço dos quadros.
- **A lista de janelas é um retrato.** O conteúdo de cada uma é vivo, mas quais são e onde estão só muda pedindo de novo: um gancho de
  avisos do Windows (`escutar`) pede quando alguma abre, fecha, anda ou troca de ordem, no máximo 60 vezes por segundo.
- **Cada janela comum tem a própria imagem.** Acervo, Pulso, editor e configurações veem só o que está embaixo deles, e desenham numa
  folha contada do próprio canto, para a borda não escorregar ao arrastar. Maximizada ou tampada, a borda descansa.
- **Desenhar não segura ninguém.** Com um app direto no monitor, o Windows demora a recolher os nossos quadros (medido: 185 ms). O desenho é
  feito sem a trava e sem esperar (`DXGI_PRESENT_DO_NOT_WAIT`), senão dock, ilha e o resto do app param junto.
- **Tela cheia vale só para a tela dela.** As bordas embaixo de um jogo descansam; as das outras telas continuam.
- **Só trabalha com vidro à vista.** Sem peça na tela, com programa por cima dos widgets ou em tela cheia, as capturas fecham.
- As funções são as de número 147, 163 e 164 da `dwmapi.dll`, sem documentação. O VLC usa as mesmas. Por isso, em cada versão do
  Windows, uma segunda cópia do Vitral (`--provar-lente`) experimenta antes; se cair, o vidro comum continua.
- Ao ligar, o Vitral mede o ritmo dos quadros antes e depois, e desliga se a tela ficou lenta.
- O Compositor comum não aceita essas imagens: é preciso o de interoperação, que só grava quando a gente pede.
- O plano anterior era uma camada D3D11 com captura por janela, como faz o [Wacisland](https://github.com/GEORGEWWWU/Wacisland). Pesaria mais.
- Evitar `WDA_EXCLUDEFROMCAPTURE`: esconde o app dos prints e, segundo o Lucent, fazia o ShadowPlay parar de gravar jogos.
- A refração tem que poder ser desligada.

## Referências

| Projeto | Licença | Serve para |
|---|---|---|
| [Wacisland](https://github.com/GEORGEWWWU/Wacisland) | MIT | Refração nativa em Rust |
| [lgwin](https://github.com/dilmurod3037729-max/liquidglass) | MIT | Captura janela por janela (C++) |
| [amazing-glass](https://github.com/tomacco/amazing-glass) | MIT | Vidro sobre conteúdo da própria página, tem Vue |
| [Windows-Liquid-glass](https://github.com/PedroRuedas/Windows-Liquid-glass) | GPL-3.0 | Só a ideia de cache do wallpaper; não copiar código |

## Medido em 2027-01-01

RTX 4060 Ti, tela de 165 Hz, papel de parede vivo em duas telas, sete widgets. Quadros por segundo do DWM:

| | sem a curva | pilha de recortes | shader |
|---|---|---|---|
| tela parada | 165 | 27 | 165 |
| dock e barra à vista | 163 | 11 | 151 a 162 |
| painel rápido aberto | | 8 | 158 |
| painel por cima do Acervo | | | 163 |
| arrastando o Acervo | | | 160 |

**Uso da placa não diz nada disso.** A pilha, só com peças do Compositor, parecia leve (menos de 1 ponto a mais) enquanto travava o PC:
o DWM remonta a imagem a cada recorte que a usa, num núcleo só, e a placa fica esperando. Para qualquer coisa que o DWM desenhe,
medir o intervalo entre quadros (`DwmFlush`), com tudo à vista. E olhar a borda **em cima de um programa**, não só da área de trabalho.

Falta ver: HDR e uma placa de vídeo fraca.

## Tema pixel

Fontes livres (OFL) com acentos do português: Jersey 10 nos títulos (20 px), VT323 no texto (16 px).
Pixelify Sans foi testada e descartada: o "C" parece "G" nesse tamanho.
Bordas em degrau são um `clip-path`, e os ícones são desenhados em grade de 8 (`src/Icone.vue`), sem biblioteca.
