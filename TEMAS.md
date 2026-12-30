# Como criar um tema para o Vitral

Este guia serve para pessoas e para agentes (Claude, GPT e outros). Um tema é uma pasta com dois arquivos: não precisa compilar nem mexer no código do app.

```
%APPDATA%\dev.vitral.app\temas\
  meu-tema\
    tema.json   a ficha: nome, formas e jeito dos ícones
    tema.css    cores, letras e acabamento
```

## Passo a passo

1. No Vitral, abra **Configurações → Aparência**, escreva um nome em **Criar um tema** e confirme. A pasta nasce com os dois arquivos completos, iguais ao tema de base, e já fica aplicada.
2. Mude os arquivos. Ao salvar, a tela acompanha em até 2 segundos.
3. Se algo estiver errado, o tema some da lista e o motivo aparece em **Aparência → Temas com problema**.
4. Passe pela lista de conferência no fim deste guia.

Sem o app aberto, dá para criar a pasta à mão. Quem está com o código do projeto pode trabalhar em `exemplos/temas/meu-tema/` e copiar para a pasta acima na hora de ver. O nome dela é o identificador do tema: só letras minúsculas sem acento, números e hífen, até 40 letras. `vidro` e `pixel` já existem.

**Agente dentro de um app da loja do Windows** (como o app do Claude): o que ele grava em `%APPDATA%` pode ir para uma cópia isolada, que o Vitral não enxerga. Se o tema não aparecer na lista, grave em outra pasta e peça para a pessoa copiar para a pasta de temas.

## tema.json

```json
{
  "nome": "Meu tema",
  "autor": "Quem fez",
  "base": "vidro",
  "comVidro": true,
  "forca": 0.72,
  "raioFechada": 18,
  "raioAberta": 24,
  "raioPainel": 20,
  "icones": "liso",
  "capaPixel": false,
  "degraus": 0
}
```

Só `nome` é obrigatório. O que faltar vem da base. Campo que não existe aqui é recusado.

| Campo | Valor | O que faz |
|---|---|---|
| `nome` | texto, até 40 letras | aparece na lista |
| `autor` | texto | aparece embaixo do nome |
| `base` | `"vidro"` ou `"pixel"` | de onde vem tudo o que o tema não definir |
| `comVidro` | `true` ou `false` | borra de verdade o que está atrás da janela. Com `false`, use placas opacas |
| `forca` | 0 a 1 | com vidro: 0 é só transparente, 1 é o borrão cheio. Sem vidro, não faz nada |
| `raioFechada` | 0 a 18 | canto da ilha recolhida, do microfone e dos grupos da barra de cima |
| `raioAberta` | 0 a 40 | canto da ilha com o player ou um aviso |
| `raioPainel` | 0 a 26 | canto dos painéis e do dock. **Repita o mesmo valor em `--raio-painel`** |
| `icones` | `"liso"` ou `"pixel"` | qual conjunto de ícones usar |
| `capaPixel` | `true` ou `false` | mostra a capa da música em pixel art |
| `degraus` | 0 a 12 | altura das barras da onda em degraus. 0 é contínua |

Para os três raios, 0 é canto reto, de 10 a 14 é moderado e de 18 para cima é bem redondo.

## tema.css

Toda regra começa com o seletor do tema, com o nome da pasta:

```css
[data-tema="meu-tema"] {
  --texto: #fff;
  --ligado: #ffb347;
}
[data-tema="meu-tema"] .mini .nome { letter-spacing: 0.02em }
```

### De onde você parte

Isto é tudo o que a base `vidro` define, e o que o seu tema herda se não mudar:

```css
[data-tema="meu-tema"] {
  --fonte: "Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif;
  --fonte-titulo: var(--fonte);
  --peso-titulo: 600;
  --letra: 13px;
  --letra-2: 12px;
  --letra-titulo: 15px;
  --texto: #fff;
  --texto-2: #ffffffd6;
  --apagado: #ffffff4d;
  --botao: #ffffff14;
  --botao-foco: #ffffff33;
  --campo: #ffffff12;
  --separador: #ffffff1f;
  --apagado-texto: #ffffff73;
  --alerta: #ff8a7a;
  --cor-cpu: #5cc8ff;
  --cor-mem: #b79dff;
  --cor-disco: #ffc35c;
  --cor-rede: #62e2a4;
  --cor-gpu: #ff8fb8;
  --ligado: #fff;
  --no-ligado: #2a2140;
  --raio-botao: 50%;
  --raio-campo: 12px;
  --raio-chave: 11px;
  --raio-dia: 10px;
  --raio-capa: 14px;
  --raio-painel: 20px;
  --placa: linear-gradient(165deg, #ffffff14, #120e1c1f 40%, #120e1c38);
  /* Janela com muito texto leva mais tinta que a ilha. */
  --placa-cheia: linear-gradient(165deg, #1d172a80, #120e1c99);
  --placa-media: linear-gradient(165deg, #1d172a59, #120e1c73);
  --menu-fundo: #2c2638f2;
  --icone-escuro: #4a4460;
  --icone-claro: #fff;
  --placa-recorte: none;
  --placa-dentro: none;
  --placa-fio: linear-gradient(135deg, #ffffffbf, #ffffff3d 28%, #ffffff1f 62%, #ffffff8c);
  --sombra-texto: 0 0 1px #00000080, 0 1px 4px #000000a6;
}
```

A base não tem mais nenhum brilho nem sombra: o brilho está só nos degradês de `--placa*` e em `--placa-fio`, e a sombra só em `--sombra-texto`. A base `pixel` define as mesmas variáveis e mais regras próprias, com placas opacas e cantos em degrau.

### Variáveis

Mudar só as variáveis já faz um tema inteiro. Comece por elas.

**Letras**

| Variável | Para que serve |
|---|---|
| `--fonte` | texto de tudo |
| `--fonte-titulo` | títulos, hora e números grandes |
| `--peso-titulo` | peso dos títulos |
| `--letra` | tamanho do texto comum. Entre 12px e 16px |
| `--letra-2` | tamanho do texto de apoio. Não menos que 11px |
| `--letra-titulo` | tamanho do título de cada cartão |
| `--sombra-texto` | sombra atrás do texto, que segura a leitura sobre o vidro. `none` em placa opaca |

**Cores**

| Variável | Para que serve |
|---|---|
| `--texto` | texto e ícones |
| `--texto-2` | texto de apoio |
| `--apagado-texto` | dias de outro mês no calendário |
| `--ligado` | destaque: botão ligado, dia de hoje, barras cheias, contador |
| `--no-ligado` | texto em cima de `--ligado` |
| `--menu-fundo` | fundo do menu do botão direito no Iniciar. Quase opaco: ele abre por cima de texto |
| `--icone-escuro`, `--icone-claro` | as duas cores dos ícones dos apps, para quem escolhe "Cores do tema". Use uma escura e uma clara do tema, bem diferentes, senão o desenho do ícone some |
| `--alerta` | microfone mudo, disco cheio, ponteiro de segundos, marca de nota |
| `--botao` | fundo de botão |
| `--botao-foco` | fundo de botão com o mouse em cima |
| `--campo` | fundo de campo de texto e de linha de lista |
| `--apagado` | trilho das barras, chave desligada e riscos |
| `--separador` | linha entre partes de um cartão |

**Cantos**

| Variável | Para que serve |
|---|---|
| `--raio-painel` | cartões. Igual ao `raioPainel` da ficha |
| `--raio-campo` | campos, linhas e botões retangulares |
| `--raio-botao` | botões pequenos. `50%` é redondo |
| `--raio-chave` | chaves, contador e botões da barra de cima |
| `--raio-dia` | dias do calendário |
| `--raio-capa` | capa da música, foto e blocos cheios do dashboard |

**Placa** (o fundo de cada cartão, desenhado por cima do vidro)

Todas aceitam qualquer valor de `background`: cor, degradê, várias camadas ou `url(data:...)`. `--placa-fio`, `--placa-dentro`, `--placa-recorte` e `--sombra-texto` aceitam `none`.

| Variável | Para que serve |
|---|---|
| `--placa` | ilha, microfone e barra de cima |
| `--placa-media` | painéis, dashboard e dock |
| `--placa-cheia` | configurações, que têm muito texto |
| `--placa-fio` | borda fina de 1px, em degradê. `none` tira |
| `--placa-dentro` | segundo fundo, 3px para dentro. Com ele, `--placa` vira uma moldura |
| `--placa-recorte` | `clip-path` do cartão, para cantos diferentes. `none` é o normal |

**Movimento**

| Variável | Para que serve |
|---|---|
| `--curva` | curva das animações |
| `--dura` | duração das animações |

Com `comVidro: true`, **não mude** `--curva` nem `--dura`: o vidro é movido pelo Windows com os mesmos valores, e os dois sairiam de sincronia. Com `false`, pode.

### Classes que um tema pode ajustar

Só para o que as variáveis não alcançam. Estes nomes são estáveis:

| Classe | O que é |
|---|---|
| `.placa` | qualquer cartão |
| `.mini`, `.mini .nome`, `.mini .de`, `.mini .linha b` | ilha recolhida, música, artista e progresso |
| `.tocador`, `.tocador .capa`, `.tocador h1` | player |
| `.onda i`, `.onda i.passou` | barras da onda, e as que já tocaram |
| `.avisos .aviso`, `.avisos .quantos`, `.avisos .pilha` | notificação, a quantidade do grupo e o grupo fechado |
| `.recado-caixa` | aviso que desce na ilha |
| `.microfone`, `.microfone.mudo` | botão do microfone |
| `.grupo-topo`, `.grupo-topo button`, `.risco`, `.sino small` | barra de cima, risco e contador |
| `.dock .placa`, `.pilula button`, `.pilula .ativo`, `.aberta` | dock, app em uso e marca de aberto. Nas laterais da tela a `.pilula` ganha `.em-pe` |
| `.bandeja button`, `.data-hora` | ícones dos apps e a hora, no canto de baixo |
| `.iniciar`, `.campo-busca`, `.fixados button`, `.linha-app`, `.menu-iniciar` | menu Iniciar: cartão, busca, fixados, linhas da lista e menu do botão direito |
| `.acervo`, `.abas-acervo`, `.aba`, `.caminho`, `.ferramentas-acervo`, `.lateral-acervo`, `.ramo`, `.itens`, `.item`, `.marcado`, `.solta`, `.menu-acervo`, `.caixa-acervo`, `.obras-acervo`, `.espiada`, `.detalhes-acervo`, `.painel-acervo`, `.faixa-busca` | Acervo, o explorador de arquivos: janela, abas, caminho, botões, lateral, um lugar dela, lista, um arquivo, o que está marcado, a pasta que vai receber o arrasto, menu do botão direito, perguntas, progresso, a prévia do Espaço, os detalhes à direita, cada um dos dois painéis e a faixa da busca. Na grade a `.itens` ganha `.em-grade` |
| `.copiados`, `.copiado` | copiados (Win + V): o cartão e cada item |
| `.arrumar`, `.partes-da-tela section` | encaixe: o cartão do Win + Z, e as partes que aparecem ao arrastar com Shift |
| `.mixer`, `.app-som`, `.tocando`, `.modos-som` | volume de cada app: o painel, uma linha, as barrinhas de quem toca e os modos |
| `.previa`, `.responder`, `.medidor` | janelas ao vivo no dock, campo de resposta dos avisos, e o volume que a ilha mostra |
| `.tela-captura`, `.lupa`, `.editor-captura`, `.folha` | captura: a tela congelada, a lupa com a cor, o editor e o papel |
| `.barra-gravacao` | a barra da gravação de tela |
| `.pulso`, `.topo-pulso`, `.cartoes-pulso`, `.tabela-pulso`, `.lado-pulso`, `.opcoes-pulso` | Pulso, o gerenciador de tarefas: a janela, o topo, os cartões com gráfico, as listas, os detalhes à direita e os botões de escolha. As cores de cada medida são `--cor-cpu`, `--cor-mem`, `--cor-disco`, `--cor-rede` e `--cor-gpu` |
| `.alternar .placa`, `.opcao`, `.opcao.atual`, `.miniatura` | Alt + Tab: painel, cada janela, a escolhida e o lugar da imagem, que o Windows pinta por cima, sempre retangular |
| `.balao .dica`, `.balao .menu` | nome do app e menu do dock |
| `.balao .do-app` | os recentes e as tarefas do app, dentro do menu |
| `.coluna .placa` | cartões da agenda, notas, notificações e painel rápido |
| `.grade button`, `.grade .atual`, `.grade .escolhido` | calendário |
| `.dash .placa`, `.cheio`, `.bloco` | dashboard, blocos cheios, e volume e brilho |
| `.config`, `.linha-opcao` | configurações |
| `button.principal` | tocar e pausar |

## Regras

- **Não mude posição, largura nem altura** de cartões e botões. O app mede e anima esses tamanhos junto com o vidro do Windows. Cor, letra, borda, sombra, canto e fundo são livres.
- **Nada de fora:** sem `@import` e sem `url(https://...)`. O app bloqueia. Fonte e imagem vão embutidas, em `url(data:...)`, e cada arquivo tem até 4 MB. O `xmlns="http://www.w3.org/2000/svg"` de um SVG embutido não conta como endereço de fora.
- **Fonte:** sem embutir, só use as que o Windows já tem, ou `VT323` e `Jersey 10`, que vêm com o app. Sempre termine com uma genérica, como `sans-serif`.
- **Sem animação que não para.** Parado, o Vitral usa 0% de processador, e um `animation: infinite` acaba com isso.
- **Leitura primeiro:** contraste de pelo menos 4,5 (fórmula da WCAG) nestes pares:
  - `--texto` e `--texto-2` sobre `--placa`, `--placa-media` e `--placa-cheia`, e também sobre `--campo` por cima delas
  - `--no-ligado` sobre `--ligado`
  - `--apagado-texto` pode ficar perto de 3
  - Com vidro, a placa é transparente: faça a conta com ela por cima de um papel de parede claro e de um escuro. O conferidor não calcula contraste.
- **Embutiu fonte de outra pessoa?** Confira se a licença deixa.

## Lista de conferência

Abra cada um com o tema ligado:

- [ ] Ilha recolhida, com música, e com o player aberto (mouse no topo da tela)
- [ ] Barra de cima inteira, e o botão de energia aberto
- [ ] Dock, o nome de um app e o menu do botão direito
- [ ] Alt + Tab, em cima de uma janela clara e de uma escura
- [ ] Menu Iniciar, com e sem busca, e o menu do botão direito dele
- [ ] Ícones dos apps em "Cores do tema" (Configurações, Aparência)
- [ ] Dashboard (`Win + W`), painel rápido (`Win + A`), agenda (`Win + N`), notas e notificações
- [ ] Configurações, com uma chave ligada e outra desligada
- [ ] Texto legível sobre papel de parede claro e escuro
- [ ] Nenhum texto cortado

Com o código do projeto em mãos, isto confere a pasta com as mesmas regras do app. Rode na pasta do projeto, com Node 24:

```
node scripts/conferir-tema.mjs caminho/da/pasta
```

## Mandar um tema para o projeto

Lá já estão `matte` e `terminal` (opacos), `frieren` e `neon` (vidro), que servem de exemplo. Coloque a sua pasta em `exemplos/temas/`, confira com o comando acima e abra um pull request com uma imagem da ilha e do dashboard.
