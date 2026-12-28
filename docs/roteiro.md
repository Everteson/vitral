# Roteiro

O que já existe e o que vem depois.

**1. Ilha**
- [x] Música atual, capa, controles, tempo e onda do som real
- [x] Vidro com transparência ajustável (`forca` em `src/temas/index.ts`)
- [ ] Refração curva na borda, estilo iOS (ver `docs/vidro.md`)
- [x] Retrátil: aparece com o mouse no topo da tela e quando a música troca
- [x] Some em jogo ou vídeo em tela cheia
- [x] Notificação nova do Windows desce na ilha, e o balão dele fica quieto
- [ ] Volume e timer na ilha

**2. Tema pixel** na mesma ilha
- [x] Troca na hora nas configurações, e fica salva

**3. Painéis**
- [x] Agenda: notificações, relógio, calendário com nota por dia, clima por hora
- [x] Abre no clique do relógio da barra do Windows
- [x] Painel rápido: luz noturna, legendas, não perturbe, volume, saída de som, brilho por monitor
- [x] Relógio da barra abre a agenda; volume da barra abre o painel rápido
- [x] Win + A (painel rápido), Win + N (agenda) e Win + W (dashboard)
- [x] Dashboard: perfil, atalhos, relógio, clima, volume, brilho, ações rápidas, player, CPU/RAM/disco, links, próximas tarefas
- [ ] Tarefas e foco
- [ ] Mixer por app (código de áudio do Mixi), clipboard, energia

**4. Barra de cima**
- [x] Esquerda: energia e notas. Centro: ilha e microfone
- [x] Direita: Bluetooth e bateria (se o PC tiver), rede, volume, hora e notificações
- [x] Desce com o mouse no topo da tela, no meio ou nos cantos, ou fica sempre visível e reserva o topo da tela
- [x] O sino abre só as notificações; a hora abre relógio, calendário e clima
- [x] Notificações agrupadas por app, com a quantidade (dá para desligar)
- [x] Notas num painel próprio, à esquerda, embaixo do botão
- [ ] Gravação de tela

**5. Dock** (substitui a barra de tarefas)
- [x] Iniciar, busca, apps fixados e abertos, indicador de janela aberta, dica com o nome
- [x] Começa com os fixados da barra do Windows, na mesma ordem
- [x] Arrastar para fixar e reordenar, menu do botão direito, lista de janelas
- [x] Aceita ícone arrastado da área de trabalho ou do Explorer, abrindo espaço onde o mouse está
- [x] Três modos: desvia das janelas, oculta sozinho, ou fixo por cima dos apps (com opção de não cobrir as janelas). Some em tela cheia nos três
- [x] Embaixo, na esquerda ou na direita da tela, e no começo, centro ou fim desse lado
- [x] Bandeja com os ícones dos apps: clique, duplo clique, menu, ordem arrastando e escolha de quais aparecem. Rede, som, bateria, data e hora são desenhados por nós
- [ ] Prévia das janelas em miniatura, e contador de notificação no ícone
- [x] Barra do Windows: mostrar, ocultar sozinha ou esconder, e devolver sempre, até se o Vitral travar
- [ ] Testar com LoL e CoD antes de esconder a barra por padrão

**6. Menu Iniciar** (tecla `Win`)
- [x] Fixados (começa com os do Iniciar do Windows), recentes e todos os apps por letra
- [x] Busca em apps, páginas das configurações e arquivos do índice do Windows, com teclado
- [x] Botão direito: fixar no Iniciar ou no dock, abrir como administrador, abrir o local do arquivo
- [x] Tecla `Win` sozinha, `Win + S`, `Win + Q` e os botões do dock; as outras combinações continuam do Windows
- [x] Alt + Tab próprio: miniaturas ao vivo, Shift e setas, mouse, `Esc` cancela, e toque rápido troca sem mostrar nada

**7. Configurações** pela bandeja: feita, com seções. Seção nova é uma tela em `src/configuracoes/` e uma linha em `secoes.ts`.

**8. Temas**
- [x] Pasta de temas, sem compilar, com a tela mudando ao salvar
- [x] Guia para pessoas e agentes: `TEMAS.md`. `npm run temas` confere os exemplos e o próprio guia
- [x] Ícones dos apps nas cores do tema, medindo o contraste de cada um
- [x] Exemplos em `exemplos/temas/`: Matte e Frieren
- [ ] Material, Windows 11, Neo, Nothing

Cada parte liga e desliga sozinha.

**9. Acervo**, o explorador de arquivos, no lugar do Explorer. Plano, medições e estudo em [`acervo.md`](acervo.md)
- [x] Parte 1: janela, abas, lista rápida e abrir arquivos
- [x] Parte 2: copiar, mover, renomear, Lixeira, desfazer, arrastar, Início com acesso rápido e recentes, formatar e ejetar
- [ ] Progresso das cópias na ilha
- [x] Parte 3: Espaço para ver foto, vídeo, música, PDF e texto, compactados, busca, Lixeira, Rede, detalhes e dois painéis
- [x] Parte 4: pastas e "mostrar na pasta" dos outros programas, `Ctrl + G` nas janelas de abrir e salvar, e os recentes de cada app no dock

**10. Para arrumar depois do Acervo**
- [x] Um dock em cada tela, com os mesmos apps, para trocar de app pela secundária sem usar o Alt + Tab. Cada um aparece e some sozinho: um jogo em tela cheia na principal esconde só o de lá. O Iniciar abre na tela em que foi clicado. A bandeja e o relógio ficam na principal
- [x] Clicar numa notificação abre a conversa, e não só o app: o endereço que vem dentro dela é entregue ao ativador do próprio app, como o Windows faz. Os botões do aviso também aparecem na ilha
- [x] Com os recados na ilha, o balão do Windows não aparece mais junto. Antes, os apps que ele acha importantes (Captura, lembretes do Chrome) furavam o modo de foco
- [ ] Responder uma mensagem escrevendo na própria ilha, para os apps que aceitam
