# Acervo

O explorador de arquivos do Vitral: nas cores dos temas, rápido em tudo e no lugar do Explorer do Windows.

## De onde vêm as ideias

As técnicas de velocidade foram estudadas no [RustyFiles](https://github.com/gelenmedya/rustyfiles), de Özer Güzel (MIT). A tela dele é feita em GPUI, que não aceita Vue nem os nossos temas, e os motores dependem uns dos outros. Por isso aqui as técnicas são reescritas. Se algum trecho for copiado, o aviso de licença dele vai junto.

Medido em 2026-12-27 num Ryzen 7 5700X, com um protótipo sem as conferências de segurança:

| | Técnica | Motor do Windows |
|---|---|---|
| Copiar 3.000 arquivos pequenos, SSD SATA | 0,6 s | 21 s |
| O mesmo, HD | 0,8 a 2,5 s | 13 s |
| Apagar 3.000 de vez, SSD | 0,2 s | 1,9 s |
| Ler uma pasta com 100 mil arquivos | 0,07 s | 0,3 s |

## Partes

**1. Janela** (feita em 2026-12-27)
- [x] Janela comum do Windows (encaixe, maximizar, Alt + Tab), com o vidro e os temas
- [x] Abas, histórico, caminho clicável e digitável, lateral com pastas e discos
- [x] Lista e grade com miniaturas, feitas para 100 mil arquivos
- [x] Ordem igual à do Windows, filtro na pasta, teclado inteiro
- [x] Atualiza sozinha quando a pasta muda
- [x] Chave "Usar no lugar do Explorer": dock, Iniciar e `Win + E`
- [x] Se o navegador embutido cair, as janelas voltam com as mesmas abas

**2. O dia a dia** (feita em 2026-12-27; a mais delicada, porque um erro aqui perde arquivo)
- [x] Copiar, mover, renomear, criar pasta, Lixeira e apagar de vez
- [x] Desfazer e refazer
- [x] Conflito de nome perguntado uma vez só, para todos
- [x] Arrastar para dentro, para fora e entre janelas, e a área de transferência do Windows
- [x] Menu do botão direito do Windows, com os programas instalados
- [x] Início com acesso rápido e recentes, os mesmos do Windows
- [x] Lateral em árvore: OneDrive, Este PC e discos
- [x] Formatar e ejetar
- [ ] Progresso das tarefas também na ilha
- [ ] Arrastar anexo de e-mail e imagem do navegador, que não são arquivos ainda

Regras da cópia:
- "Substituir" escreve com outro nome e só troca no fim.
- Mover entre discos só apaga a origem depois de conferir a cópia.
- Em HD, um arquivo grande por vez.
- Nada segue atalho de pasta (junção), nem para copiar nem para apagar.
- Para outro programa, um arrasto nosso nunca responde "movido": quem recebe essa resposta apaga a origem.
- Os testes usam só pastas temporárias.

**3. Ver e achar** (feita em 2026-12-27)
- [x] Espaço mostra o arquivo por cima da lista: foto, vídeo, música, PDF, texto, fonte e o que tem num compactado. E um painel de detalhes à direita
- [x] RAR, ZIP e 7z abrindo como pasta, com senha e em partes, extrair, e criar ZIP e 7z. Para ler, o [`rarchive`](https://github.com/gelenmedya/rarchive) (MIT, Rust puro). Criar RAR não dá: o formato é fechado do WinRAR
- [x] Busca nas pastas de dentro (Enter no filtro), com os achados aparecendo enquanto procura
- [x] Tamanho das pastas, nos detalhes e, para quem ligar, na coluna
- [x] Lixeira (ver, espiar, restaurar, apagar e esvaziar) e Rede
- [x] Dois painéis
- [x] Histórico da velocidade ao copiar, como no Windows
- [x] Índice de nomes do PC todo, usado também pela busca do Iniciar. Com ele, procurar em `F:\PROGRAMAS` caiu de mais de 50 segundos para 0,1

Como a busca no PC inteiro funciona:
- A primeira leitura passa por todas as pastas. No PC de teste, com 1,7 milhão de arquivos, levou 10 segundos com o disco na memória; um HD frio pode levar alguns minutos.
- Quem quiser aprova a leitura rápida, em Configurações > Acervo. O Vitral se abre outra vez como administrador, só para ler a tabela de nomes do NTFS (MFT), manda os nomes por um cano e fecha. Esse ajudante não grava nada nem recebe ordens, e o Vitral de sempre continua sem permissão. A lista de antes só sai quando a nova chega inteira. Pasta perto da raiz que a conta não pode abrir continua fechada na lista.
- Depois, quem avisa o que mudou é o diário do NTFS (USN), lido sem administrador. O aviso não traz o nome, só a pasta, e ela é lida de novo. Se o Vitral ficou fechado, ele recupera o que perdeu ao abrir; se o diário já passou, lê o disco outra vez.
- A lista fica no disco e é aberta mapeada, então quase não pesa na memória. Ela guarda nomes, e o tamanho e a data vêm do disco na hora de mostrar.
- Sem a lista ligada, ou num disco sem NTFS, a busca anda pelas pastas como antes.

Regras dos compactados:
- Nome de dentro que aponta para fora da pasta (`..`, `C:`) não é extraído, e a pessoa é avisada.
- Extrair escreve numa pasta escondida ao lado, e só aparece no lugar quando terminou inteiro. Cancelou ou a senha estava errada, não sobra nada.
- O que veio da internet continua marcado, e o Windows ainda avisa antes de abrir um programa.
- Dentro de um compactado é só leitura. Abrir um arquivo de lá abre uma cópia em `%TEMP%\Vitral\abertos`, apagada na próxima vez que o Vitral abre.
- A senha fica só na memória, até o Vitral fechar.

**4. No lugar do Explorer**
- [x] Pastas abertas por outros programas caem no nosso
- [x] "Mostrar na pasta" e "abrir local do arquivo" abrem com o arquivo marcado, um ou vários. Se a pasta já está na frente de uma janela do Acervo, é essa que vem
- [x] `Ctrl + G` com uma janela "Abrir" ou "Salvar como" na frente leva ela para a pasta que está aberta no Acervo. De novo, vai para a próxima
- [x] Botão direito no dock com os recentes e as tarefas de cada app, os mesmos da barra do Windows

## O que o Explorer tem

Mapa feito em 2026-12-27, com o Explorer do Windows 11 como gabarito. A coluna diz onde cada coisa entra.

| Área | Já temos | Falta |
|---|---|---|
| **Início** | acesso rápido, frequentes, recentes, tirar dos recentes | favoritos, compartilhados e Galeria (depois) |
| **Lateral** | OneDrive e discos em árvore, Este PC, fixados, Lixeira e Rede | |
| **Mexer** | copiar, mover, recortar, colar, renomear um ou vários, Lixeira, apagar de vez, desfazer e refazer | |
| **Arrastar** | para pasta, lateral, caminho, aba, outra janela e outro programa; Ctrl copia, Shift move, Ctrl + Shift cria atalho | começar com o botão direito (depois) |
| **Novo** | pasta, arquivo de texto, e os outros pelo menu do Windows | |
| **Botão direito** | o nosso, e o do Windows em "Mais opções" ou Shift + botão direito | |
| **Discos** | espaço livre, formatar e ejetar | mapear unidade de rede (depois) |
| **Ver** | lista, grade, ordem por coluna, ocultos, final do nome, painel de detalhes, dois painéis | tamanhos de ícone, agrupar, escolher e esticar colunas (depois) |
| **Marcar** | teclado, laço, Ctrl e Shift | inverter seleção, caixinhas (depois) |
| **Procurar** | filtro na pasta, e busca nas pastas de dentro | no PC inteiro, a partir do Início |
| **Compactados** | abrir como pasta, extrair, criar ZIP e 7z | |
| **Lixeira** | ver, restaurar, apagar e esvaziar | |
| **Rede e celular** | computadores da rede, e caminho `\\servidor\pasta` digitado | celular por cabo continua no Explorer |
| **OneDrive** | abre, marca o que só está na nuvem, e o resto pelo menu do Windows | bolinha de sincronizado (depois) |

**Depois:** histórico do `Win + V` e refração na borda do vidro.

## Dá para substituir o Explorer?

O `explorer.exe` faz dois trabalhos, e eles se separam.

**Gerenciador de arquivos: dá, em três níveis.**

1. **Os nossos atalhos** (parte 1). Dock, Iniciar e `Win + E` abrem o nosso. Não mexe no registro e desliga na hora.
2. **Pastas abertas por outros programas** (parte 4). O Vitral percebe a janela do Explorer que outro programa abriu, deixa ela transparente, pergunta a ela em que pasta está, abre a mesma no Acervo e fecha a dela.
3. **"Abrir o local do arquivo"** (parte 4). É o mesmo caminho: o arquivo marcado na janela do Explorer sai marcado no Acervo.

**Por que não pelo registro.** O jeito comum é escrever em `HKCU\Software\Classes\Folder\shell\open\command`. Só que um vírus faz o mesmo gesto para virar administrador, e o RustyFiles foi acusado pelo Defender por causa disso. Além de falso alarme, uma linha de comando não leva qual arquivo marcar ([#6557](https://github.com/gelenmedya/rustyfiles/issues/6557), [#782](https://github.com/gelenmedya/rustyfiles/issues/782)). Vigiando a janela, nada fica escrito no Windows: com o Vitral fechado ou desinstalado, o Explorer abre como sempre, sem nada para devolver.

Regras (`acervo/tomar.rs`):
- O que não é pasta (Painel de Controle, celular, resultado de busca) volta a aparecer no Explorer. Se em 4 segundos não deu para saber o que é, também.
- "Abrir no Explorer do Windows", no menu do Acervo, abre nele de verdade. Janelas abertas a partir dessa continuam nele.
- As janelas do Explorer que já estavam abertas não são tocadas.
- A do Explorer só fecha depois que a nossa apareceu, e nenhuma fica transparente para trás ao desligar ou sair.

Continuam no Explorer do Windows: Painel de Controle, celular por cabo e o que for `::{CLSID}`.

**Casca do Windows (barra, área de trabalho, bandeja): não por agora.** O Vitral já cobre a barra, a bandeja e o Iniciar por cima dela. Tirar o `explorer.exe` de vez mexe no `Winlogon\Shell`, e se o Vitral não abrir a pessoa fica com a tela preta. Além disso, o motor de cópia e a Lixeira do Windows precisam dele de pé.

A janela "Abrir / Salvar" dos outros programas continua a do Windows: trocar exige carregar uma DLL nossa dentro deles, o que é arriscado com antitrapaça de jogo. O `Ctrl + G` resolve a parte que incomoda, que é achar a pasta. Ele faz o que a pessoa faria: `Ctrl + L`, a pasta e Enter, só na barra de endereço. Escrever no campo do nome e confirmar parece mais simples, mas no teste isso salvou o arquivo na pasta errada.
