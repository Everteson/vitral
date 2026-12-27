# Vidro: o que já sabemos

Pesquisa de 2026-12-26. Os custos abaixo são os relatados pelos autores, não medidos aqui.

**Base (feita):** `HostBackdropBrush` do Windows por baixo do WebView2 transparente. Borra o que está atrás de verdade.
**Falta:** refração curva na borda, como no Liquid Glass do iOS.

## Decisões

- Nenhuma lib web enxerga atrás da janela. CSS puro faz a borda clara e o brilho.
- `Windows.UI.Composition` não faz distorção (a Microsoft marca o `DisplacementMapEffect` como não suportado ali).
- Refração: camada própria em D3D11/HLSL só na borda, com captura por janela (`Windows.Graphics.Capture`).
  Ponto de partida: [Wacisland](https://github.com/GEORGEWWWU/Wacisland) (Rust, MIT, `windows` 0.58).
- Evitar `WDA_EXCLUDEFROMCAPTURE`: esconde o app dos prints e, segundo o Lucent, fazia o ShadowPlay parar de gravar jogos.
- Wallpaper parado fica em cache; só captura quando uma janela entra atrás do vidro.
- A refração tem que poder ser desligada.

## Referências

| Projeto | Licença | Serve para |
|---|---|---|
| [Wacisland](https://github.com/GEORGEWWWU/Wacisland) | MIT | Refração nativa em Rust |
| [lgwin](https://github.com/dilmurod3037729-max/liquidglass) | MIT | Captura janela por janela (C++) |
| [amazing-glass](https://github.com/tomacco/amazing-glass) | MIT | Vidro sobre conteúdo da própria página, tem Vue |
| [Windows-Liquid-glass](https://github.com/PedroRuedas/Windows-Liquid-glass) | GPL-3.0 | Só a ideia de cache do wallpaper; não copiar código |

## Só um teste resolve

Camada D3D11 estável entre o vidro e o WebView2; custo com vídeo atrás; dois monitores; HDR; memória total.

## Tema pixel

Fontes livres (OFL) com acentos do português: Jersey 10 nos títulos (20 px), VT323 no texto (16 px).
Pixelify Sans foi testada e descartada: o "C" parece "G" nesse tamanho.
Bordas em degrau são um `clip-path`, e os ícones são desenhados em grade de 8 (`src/Icone.vue`), sem biblioteca.
