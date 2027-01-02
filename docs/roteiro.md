# Roteiro

O que já existe e o que vem depois.

**1. Ilha**
- [x] Música atual, capa, controles, tempo e onda do som real
- [x] Vidro com transparência ajustável (`forca` em `src/temas/index.ts`)
- [x] Refração curva na borda, estilo iOS, com opção (ver `docs/vidro.md`)
- [x] Retrátil: aparece com o mouse no topo da tela e quando a música troca
- [x] Some em jogo ou vídeo em tela cheia, ou vem só com o mouse na beirada (com opção)
- [x] Notificação nova do Windows desce na ilha, e o balão dele fica quieto, com a foto de quem mandou e a imagem que veio junto
- [x] Volume na ilha, com as teclas do teclado, no lugar do balão do Windows
- [ ] Timer na ilha

**2. Tema pixel** na mesma ilha
- [x] Troca na hora nas configurações, e fica salva

**3. Painéis**
- [x] Agenda: notificações, relógio, calendário com nota por dia, clima por hora
- [x] Google Agenda e outras por endereço iCal, só leitura, nas notas, no calendário, no dashboard e nos widgets
- [x] Abre no clique do relógio da barra do Windows
- [x] Painel rápido: luz noturna, legendas, não perturbe, volume, saída de som, brilho por monitor
- [x] Relógio da barra abre a agenda; volume da barra abre o painel rápido
- [x] Win + A (painel rápido), Win + N (agenda) e Win + W (dashboard)
- [x] Dashboard: perfil, atalhos, relógio, clima, volume, brilho, ações rápidas, player, CPU/RAM/disco, links, próximas tarefas
- [ ] Tarefas e foco
- [x] Mixer por app, com o motor do Mixi: saída por app, microfone, modos e o automático
- [x] Energia: modo do Windows, plano, tempo da tela e do sono, manter acordado, desligar mais tarde e quanto a CPU e a placa gastam

**4. Barra de cima**
- [x] Esquerda: energia e notas. Centro: ilha e microfone
- [x] Direita: Bluetooth e bateria (se o PC tiver), rede, volume, hora e notificações
- [x] Desce com o mouse no topo da tela, no meio ou nos cantos, ou fica sempre visível e reserva o topo da tela
- [x] O sino abre só as notificações; a hora abre relógio, calendário e clima
- [x] Notificações agrupadas por app, com a quantidade (dá para desligar)
- [x] Notas num painel próprio, à esquerda, embaixo do botão
- [x] Gravação de tela

**5. Dock** (substitui a barra de tarefas)
- [x] Iniciar, busca, apps fixados e abertos, indicador de janela aberta, dica com o nome
- [x] Começa com os fixados da barra do Windows, na mesma ordem
- [x] Arrastar para fixar e reordenar, menu do botão direito, lista de janelas
- [x] Aceita ícone arrastado da área de trabalho ou do Explorer, abrindo espaço onde o mouse está
- [x] Três modos: desvia das janelas, oculta sozinho, ou fixo por cima dos apps (com opção de não cobrir as janelas). Some em tela cheia nos três
- [x] Embaixo, na esquerda ou na direita da tela, e no começo, centro ou fim desse lado
- [x] Bandeja com os ícones dos apps: clique, duplo clique, menu, ordem arrastando e escolha de quais aparecem. Rede, som, bateria, data e hora são desenhados por nós
- [x] Prévia das janelas ao vivo, que anda junto com o balão de um app para o outro
- [ ] Contador de notificação no ícone
- [x] Barra do Windows: mostrar, ocultar sozinha ou esconder, e devolver sempre, até se o Vitral travar
- [x] Testado com LoL e CoD com a barra escondida
- [x] Abre por uma tarefa de login, na frente da fila do Windows, e a barra some antes de as nossas telas ficarem prontas

**6. Menu Iniciar** (tecla `Win`)
- [x] Fixados (começa com os do Iniciar do Windows), recentes e todos os apps por letra
- [x] Busca em apps, páginas das configurações e arquivos do índice do Windows, com teclado
- [x] Busca que responde e faz: contas, medidas, moedas e ordens como "desligar em 1h". `npm run busca` confere
- [x] Atualizar com um clique, com o instalador conferido pela conta que o GitHub publica
- [x] Botão direito: fixar no Iniciar ou no dock, abrir como administrador, abrir o local do arquivo
- [x] Tecla `Win` sozinha, `Win + S`, `Win + Q` e os botões do dock; as outras combinações continuam do Windows
- [x] Alt + Tab próprio: miniaturas ao vivo, Shift e setas, mouse, `Esc` cancela, e toque rápido troca sem mostrar nada
- [x] Alt + Tab em rolo: as janelas ao vivo numa fita fechada em 3D, que gira até a próxima; ou lado a lado, como antes
- [x] Minimizar e voltar com a janela escorrendo até o ícone dela no dock, ou se desfazendo em blocos no Pixel

**7. Configurações** pela bandeja: feita, com seções. Seção nova é uma tela em `src/configuracoes/` e uma linha em `secoes.ts`.

**8. Temas**
- [x] Pasta de temas, sem compilar, com a tela mudando ao salvar
- [x] Camaleão: o vidro nas cores do papel de parede
- [x] Guia para pessoas e agentes: `TEMAS.md`. `npm run temas` confere os exemplos e o próprio guia
- [x] Ícones dos apps nas cores do tema, medindo o contraste de cada um
- [x] Exemplos em `exemplos/temas/`: Matte, Frieren, Terminal de campanha e Neon da chuva
- [ ] Material, Windows 11, Neo, Nothing

Cada parte liga e desliga sozinha.

**9. Acervo**, o explorador de arquivos, no lugar do Explorer. Plano, medições e estudo em [`acervo.md`](acervo.md)
- [x] Parte 1: janela, abas, lista rápida e abrir arquivos
- [x] Parte 2: copiar, mover, renomear, Lixeira, desfazer, arrastar, Início com acesso rápido e recentes, formatar e ejetar
- [x] Progresso das cópias na ilha, com pausar e cancelar
- [x] Parte 3: Espaço para ver foto, vídeo, música, PDF e texto, compactados, busca, Lixeira, Rede, detalhes e dois painéis
- [x] Parte 4: pastas e "mostrar na pasta" dos outros programas, `Ctrl + G` nas janelas de abrir e salvar, e os recentes de cada app no dock

**10. Para arrumar depois do Acervo**
- [x] Um dock em cada tela, com os mesmos apps, para trocar de app pela secundária sem usar o Alt + Tab. Cada um aparece e some sozinho: um jogo em tela cheia na principal esconde só o de lá. O Iniciar abre na tela em que foi clicado. A bandeja e o relógio ficam na principal
- [x] Clicar numa notificação abre a conversa, e não só o app: o endereço que vem dentro dela é entregue ao ativador do próprio app, como o Windows faz. Os botões do aviso também aparecem na ilha
- [x] Com os recados na ilha, o balão do Windows não aparece mais junto. Antes, os apps que ele acha importantes (Captura, lembretes do Chrome) furavam o modo de foco
- [x] Responder uma mensagem escrevendo na própria ilha, para os apps que aceitam (o WhatsApp aceita; o Discord não manda o campo)
- [x] Foto de quem mandou, com o app no canto, e a figura que vem no aviso, na ilha e na agenda. Lidas na hora, porque muitos apps apagam o arquivo, e só de um disco do PC

**11. O que o Windows faz pela metade** (0.7.0)
- [x] Copiados no `Win + V`: histórico cifrado, com busca, fixados, imagem, arquivo e "colar sem formatação"
- [x] Captura no `Win + Shift + S` e no `Print Screen`: área, janela ou tela, com editor, borrão e texto da imagem
- [x] Busca no PC inteiro, no Iniciar e no Acervo, sem administrador. Com ele, uma vez só e se a pessoa quiser, a primeira leitura vem da tabela de nomes do disco
- [x] Encaixe de janelas: divisões próprias por tela, `Shift` ao arrastar, `Win + Z`, app que volta para onde ficou e arrumação guardada
- [x] Gravação de tela, no mesmo lugar da captura: `Win + Shift + R`, som do PC, microfone (começa desligado), pausa, 30 ou 60 quadros. A barra e a moldura não saem no vídeo
- [x] As nossas divisões ao parar o mouse no maximizar, no lugar das do Windows
- [x] Pulso, o gerenciador de tarefas: processos por app, desempenho, histórico do uso, portas, quem está usando um arquivo, serviços e o que liga com o Windows
- [x] Pulso com serviço de administrador, opcional: rede e disco por programa, temperatura dos Ryzen e encerrar programas de administrador
- [x] Mural: papel de parede em vídeo, um por tela, com os vídeos da pessoa e os que ela já baixou no Wallpaper Engine
- [x] Mural: cenas do Wallpaper Engine, com motor próprio em [`src-tauri/cena`](../src-tauri/cena): camadas, efeitos, partículas, bonecos com ossos, textos e roteiros
- [x] Menu do botão direito da área de trabalho no tema, com as opções do Windows
- [x] Menu do Vitral na bandeja com ícones e a cara do tema, ícones dos apps em pixel art no tema de pixel, e trocar o ícone de um app pelo dock
- [x] Mural: páginas da web, sem internet até a pessoa liberar, e as opções que o autor deixou em cada papel de parede
- [x] Mural: cenas em 3D, com luz, sombra, reflexo, neblina e passeio de câmera; vídeo dentro de cena, cliques e atalhos
- [x] Mural: cenas até cinco vezes mais leves na placa de vídeo. `cargo run --release --features medir --example gasto` mostra onde vai o tempo de cada uma
- [x] Mural: efeito com máscara só desenha onde a máscara está pintada ([`retalho.rs`](../src-tauri/cena/src/retalho.rs)), e trocar de papel de parede não deixa mais o próximo pesado. Nas 107 cenas de prova, 246 ms por quadro viraram 93
- [x] Widgets na área de trabalho: sete, em três tamanhos, por tela, atrás das janelas. Cobertos, param de trabalhar
- [x] Tela de descanso: o papel de parede do Mural (o mesmo ou outro) com a hora, o clima, a agenda e a música, no seu tema, e depois a senha do Windows
- [x] Mural: cor, encaixe, inverter, velocidade e volume de cada papel de parede
- [x] Mural: luz volumétrica de ponto e de cone, e cenas com centenas de camadas mais leves
- [x] Mural: bonecos com os efeitos no lugar em que o autor pintou, coisas penduradas nos ossos, texto com contorno e zoom da câmera
- [x] Mural: luz volumétrica do sol, recorte de luz e ossos em modelo 3D. Conferidos no Engine com 19 cenas de prova feitas aqui, porque nenhuma das 72 do PC usa
- [x] Pulso: abrir no lugar do `taskmgr`, e temperatura por núcleo
- [ ] Pulso: provar os sensores num Intel de verdade, e as ventoinhas da placa-mãe. Regras e partes em [`gerenciador.md`](gerenciador.md)

## Palco, o PC pelo controle

- [x] Abre quando o controle liga, e fecha quando ele desliga, com opção para cada um
- [x] Início com o que foi usado por último, jogos da Steam, Riot, Epic, GOG e Xbox com capa e tempo jogado, e apps
- [x] Painel do botão Xbox por cima de qualquer programa: volume, brilho, som, microfone, trocar de app e energia
- [x] Modo mouse, com o teclado na tela do Windows
- [x] Busca com teclado próprio
- [ ] Assistir: Stremio, YouTube, Crunchyroll e Netflix, com "continuar assistindo"
- [ ] Ajustes por jogo: tela, som e botões
- [x] FPS, placa de vídeo, processador e gravação no painel, e contador no canto do jogo
- [x] Jogo em tela cheia exclusiva: o painel o devolve para ela ao fechar. Conferido com [`tela_cheia.rs`](../src-tauri/examples/tela_cheia.rs)
- [ ] Salvar os últimos 30 segundos, e o Discord no painel
- [ ] Controles que não falam XInput (PlayStation e Switch)
- [ ] Sons, tempo de jogo por semana e dois controles
