# Pulso, o gerenciador de tarefas

O que está pesando, por que um programa travou e o que aconteceu enquanto você não olhava, nas cores dos temas. As partes 1 a 5 estão prontas no essencial, sem administrador. A 6, a 7 e a 8 funcionam com o modo administrador ligado. Faltam as ventoinhas da placa-mãe e provar o Intel.

## De onde vêm as ideias

O [Argus](https://github.com/Ray-lea/Argus) mostra o que um gerenciador pode ter a mais que o do Windows. A licença dele é AGPL-3.0 e a nossa é MIT, então **nenhum código dele entra aqui**, nem traduzido ou adaptado. Dá para ler a documentação e o código para entender como funciona. O nosso é escrito do zero, a partir da documentação do Windows e do PawnIO.

| O diferencial | Aqui |
|---|---|
| Histórico: o que pesava em qualquer momento dos últimos 30 dias | parte 3 |
| Quem está prendendo um arquivo ou pasta | parte 2 |
| Conexões e portas, com o programa dono | parte 4 |
| Aviso de vazamento: alças que só sobem, filhos que se acumulam, sobras paradas | parte 4 |
| Temperatura e saúde dos discos, uso da GPU por programa | parte 4 |
| Regras por programa: prioridade e modo de eficiência a cada abertura | parte 5 |
| O que liga com o Windows, e serviços | parte 5 |
| Encerrar, suspender e olhar os arquivos de programas do sistema e de administrador | parte 6 |
| Disco separado de rede por programa, rede por programa, desgaste dos discos | parte 6 |
| Temperatura da CPU por núcleo, energia e ventoinhas | parte 7 |
| Abrir no lugar do Gerenciador do Windows | parte 8 |

## O que dá sem administrador

Medido em 2026-12-28 num PC com 308 processos, com uma sonda que só lê:

| | Resultado |
|---|---|
| CPU, memória, threads, alças e E/S de todos os processos | uma chamada, 5,5 ms. A CPU veio de 302 e a memória dos 308 |
| Caminho do programa | 192 de 308. Os outros são do sistema: mostrar só o nome |
| Quem prende um **arquivo** (Restart Manager) | funciona, 38 ms |
| Quem prende uma **pasta** | o Restart Manager recusa. O caminho é olhar as alças |
| Alças abertas no sistema | 153 mil em 18 ms, mas só dá para saber o nome nas de 181 dos 304 processos |
| Portas TCP e UDP com o dono | menos de 1 ms |
| GPU por programa (contadores do Windows) | funciona, 601 contadores. Cerca de 2 s na primeira leitura pelo PowerShell; falta medir direto |
| Temperatura dos discos | veio em 2 dos 3 |
| Saúde dos discos | "boa" ou "ruim" vem. O desgaste em detalhe foi negado |

A E/S de cada programa soma disco, rede e conversa entre programas. Na tela ela se chama "E/S", e nunca "disco".

## O que o Vitral já tem

- `sistema.rs`: CPU e RAM do PC todo.
- `apps.rs` e `dock.rs`: nome, ícone e janelas de cada app, e a regra que junta as janelas do mesmo app.
- `mixer.rs`: a árvore de processos, que acha o dono de um WebView2.
- Acervo: a janela comum do Windows com vidro e temas, a lista que aguenta 100 mil linhas, e o menu do botão direito.
- `atalhos.rs`: o gancho de teclado.

## Partes

**1. Processos**
- [x] Janela própria, como a do Acervo. Nada roda com ela fechada
- [x] Por app (com os filhos dentro), em árvore e em lista. Busca por nome, PID e título da janela
- [x] CPU, memória, E/S e alças, com ordem por coluna. A lista não pula enquanto o mouse está em cima
- [x] Encerrar, encerrar com os filhos, suspender, prioridade, modo de eficiência, abrir a pasta no Acervo
- [x] "Não responde", e há quanto tempo
- [x] Resumo no topo: CPU, memória, GPU e discos
- [x] Abrir pelo dock, pelo Iniciar e por um atalho

**2. Por que travou**
- [x] Soltar um arquivo ou pasta na janela e ver quem está usando, com o botão de encerrar
- [x] No Acervo: "Quem está usando?" no botão direito e no erro de "arquivo em uso" ao apagar, mover ou renomear
- [ ] Num app travado: o que ele espera (outro programa, uma trava, a rede), pela cadeia de espera do Windows
- [ ] Quais arquivos um programa tem abertos
- [x] Dizer quando a resposta é parcial, porque há processos que não dá para olhar

**3. Histórico**
- [x] Uma linha a cada 5 segundos: os totais e os 20 programas que mais pesam, só com o nome do programa, sem título de janela
- [x] Gráfico de 5 minutos a 30 dias. Clicar num ponto mostra quem pesava ali
- [x] Buraco no gráfico quando o PC dormiu ou o Vitral estava fechado, em vez de zero
- [x] Um arquivo por dia, limite de dias, e "apagar tudo". Medido: cerca de 2,5 MB por dia, 75 MB em 30, então não precisou juntar os dias velhos
- [x] Desligado para quem instala do zero, como as outras coisas que gravam

**4. Portas, vazamentos e peças**
- [x] Portas e conexões por programa: "quem está na 8080?"
- [ ] Vazamento: alças que só sobem, filhos que se acumulam, sobras paradas. Aviso na ilha, com "ignorar este"
- [x] GPU por programa. Temperatura e energia da placa, só nas NVIDIA
- [x] Temperatura e saúde dos discos (SATA provado; NVMe escrito, sem um para provar)

**5. O que liga com o Windows**
- [x] Itens de inicialização do registro e das pastas, do usuário e do PC: ligar e desligar do jeito do Windows, sem apagar
- [x] Os dos apps da loja e das tarefas agendadas
- [ ] Regras por programa: prioridade e eficiência a cada abertura
- [x] Serviços: ver, e ligar, parar e reiniciar com a aprovação do Windows

**6. Modo administrador** (opcional, desligado de fábrica)

Sem o serviço, encerrar um programa de administrador, mexer num serviço e mudar a inicialização de todas as contas já funcionam: o Vitral abre uma cópia dele como administrador só para aquilo, o Windows pede a aprovação a cada vez, e ela sai.

- [x] Um serviço pequeno do Windows, num programa separado, só com o que precisa de administrador. O Vitral continua rodando como usuário comum
- [x] Encerrar, suspender, prioridade e eficiência de programas de administrador e do sistema, menos os críticos
- [x] Quem prende um arquivo que a pessoa não abre
- [x] Rede por programa (eventos do Windows, ETW), e disco separado da rede. O que o Windows grava depois, a partir do cache, conta como dele
- [x] Desgaste e horas de uso dos discos (deu para fazer sem administrador)
- Ligar e parar serviços, e a inicialização do PC todo, continuam pedindo a aprovação do Windows a cada vez. De propósito: pelo serviço, qualquer programa da mesma conta poderia parar um antivírus sem ninguém ver

**7. Sensores no kernel** (opcional, precisa da 6)
- [x] Temperatura e energia dos AMD Ryzen
- [x] Temperatura de cada bloco de núcleos nos Ryzen, que é o que eles têm
- [ ] Intel: escrito pelo manual do processador, com temperatura de cada núcleo e energia. **Ainda não rodou num de verdade**
- [ ] Ventoinhas e temperaturas da placa-mãe, só nos chips conhecidos. Sensor desconhecido fica de fora, sem adivinhar. Aqui não basta ler: para chegar no sensor é preciso escrever nas portas do chip que também manda nas ventoinhas, então só com alguém na frente do PC para testar
- [x] Os mesmos números no histórico e na dashboard

**8. No lugar do Gerenciador do Windows** (opcional, precisa da 6)
- [x] `Ctrl + Alt + Del`, o menu da barra e o `taskmgr` abrem o nosso
- [x] Se a janela não aparecer em 6 segundos, ou com o Vitral fechado, abre o do Windows
- [x] Devolver ao desligar, ao tirar o modo administrador e ao desinstalar, antes de tirar o arquivo
- [x] Se outro programa já está nessa chave, não mexe e diz qual é

O Windows às vezes abre o gerenciador já como administrador, e o que está anotado na chave herda esse poder. Por isso o anotado é o arquivo de `Program Files`, que ignora a linha de comando, nunca abre o Vitral, e só faz um aviso: "abra o Pulso". Quem abre a janela é o Vitral que já está rodando como a pessoa.

A 1 é a base de todas. A 2, a 3, a 4 e a 5 não dependem uma da outra. A 7 e a 8 precisam da 6. Quem não ligar a 6 tem tudo da 1 à 5.

## Administrador e kernel

**O driver não é nosso.** Um driver próprio precisaria da assinatura da Microsoft. O caminho é o [PawnIO](https://pawnio.eu), já assinado, que o Argus e o LibreHardwareMonitor também usam. Ele só aceita módulos assinados pelo autor.
- O driver é GPL-2.0, com uma exceção escrita para programas que falam com ele só por IOCTL, que é o nosso caso: o Vitral continua MIT. Os módulos são LGPL-2.1: o aviso e a licença vão junto.
- Não vem no nosso instalador. Por enquanto a pessoa instala à parte, e a tela diz onde.
- Se outro programa já instalou, usa o que está lá. Ao desligar, fica no PC, porque outros podem usar.
- Só leitura: o serviço nunca escreve em registrador do processador.

**Aprovações.** Cada uma é um pedido do próprio Windows (UAC), na hora em que a pessoa liga a chave, com uma tela antes dizendo o que ela libera:

| Chave | O que o Windows pede | Desfazer |
|---|---|---|
| Modo administrador | uma vez, para instalar o serviço. Outra quando ele for atualizado | "Remover o serviço", e na desinstalação |
| Sensores no kernel | uma vez, para instalar o PawnIO, se ainda não houver | desligar a chave. O driver sai pelos Aplicativos do Windows |
| No lugar do Gerenciador | uma vez | desligar a chave |

**O serviço é a parte mais perigosa do Vitral inteiro**, porque roda com poder total. Regras dele:
- Mora em `Program Files`, onde só administrador escreve. Nunca roda da pasta do usuário: qualquer programa poderia trocar o arquivo e ganhar poder total.
- Só faz uma lista fechada de pedidos. Não abre programa, não escreve arquivo e não carrega driver a pedido de ninguém.
- Só atende a conta que instalou, por um canal local, conferindo quem chama. Recusa programas em área isolada.
- Confere de novo, por conta própria, o processo crítico e a hora em que ele abriu. Não confia no que a tela mandou.
- Mesmo assim, outro programa da mesma conta poderia pedir essas coisas a ele. A tela da chave tem de dizer isso.
- Atualizar troca o arquivo de uma vez só.
- Só roda com o Pulso aberto: sem ninguém ligado há meio minuto, ele fecha. Quem quer a temperatura com a janela fechada liga uma chave à parte, e aí ele fica, só lendo o sensor.
- Tem revisão de segurança própria antes de publicar.

**Antitrapaça**
- LoL (Vanguard): o PawnIO e o driver do Vanguard estavam carregados juntos no PC de teste. Falta provar com uma partida.
- FACEIT: há [relato de que bloqueia o PawnIO](https://github.com/Rem0o/FanControl.Releases/discussions/3537). Avisar na tela da chave.
- Call of Duty (Ricochet): não achei relato nem de um lado nem do outro. Provar antes.

**Antivírus.** A troca do Gerenciador usa uma chave do registro (IFEO) que vírus também usam, e o Argus relata alarmes do Kaspersky e do Malwarebytes por causa dela. Por isso é a última parte. Se já houver outro programa nessa chave, não mexer: avisar e pedir para a pessoa desligar por lá.

## Regras

- **Encerrar é irreversível.** Antes, conferir que o número ainda é do mesmo programa, pela hora em que ele abriu: o Windows reaproveita os números.
- Processo crítico do Windows nunca é encerrado: a tela azul é na hora. Nem oferecer.
- A pergunta segue o costume do Windows, com **Encerrar** já selecionado, e diz quantos filhos vão junto.
- Jogo com antitrapaça: só os números que o Windows dá de todos. Não abrir as alças dele, nem suspender ou mudar a prioridade.
- Olhar o nome de uma alça pode travar para sempre em alguns tipos. Só arquivos em disco, numa thread que possa ser abandonada, com tempo limite.
- Temperatura de disco: perguntar só aos drivers do próprio Windows. A documentação do Argus relata travamento do PC com alguns de fabricante.
- Os testes encerram só programas que eles mesmos abriram. O serviço e o driver são testados primeiro numa máquina virtual.

## Como ficou por dentro

| `src-tauri/src/pulso/` | |
|---|---|
| `processos.rs` | todos os processos numa chamada (`NtQuerySystemInformation`), e quem é de quem |
| `maquina.rs` | processador, memória, discos, rede e placa de vídeo (contadores do Windows e a biblioteca da NVIDIA) |
| `preso.rs` | quem usa um arquivo ou pasta: `FileProcessIdsUsingFileInformation`, que também responde para pasta |
| `agir.rs` | encerrar, suspender, prioridade e eficiência, com as travas |
| `historico.rs` | o caderno de cada dia |
| `cru.rs`, `mexer.rs`, `acordo.rs` | o que o Vitral e o serviço têm em comum: a lista de processos, as travas e os pedidos aceitos |
| `servico.rs` | instalar, tirar e chamar o serviço |
| `../bin/vitral-servico/` | o serviço: o canal, os eventos de rede e disco, e o sensor do processador. `gerente.rs` é o que atende no lugar do `taskmgr` |
| `portas.rs`, `servicos.rs`, `aoligar.rs`, `pecas.rs` | conexões, serviços, inicialização e as peças do PC |

Medido com 326 processos: ler tudo leva uns 14 ms, com a placa de vídeo por programa junto.

## Metas

| | |
|---|---|
| Abrir a janela | menos de 0,5 s |
| Com a janela aberta, uma leitura por segundo | menos de 1% de CPU |
| Só gravando o histórico | menos de 0,2% de CPU e 10 MB a mais |
| 30 dias de histórico | menos de 100 MB (conta a confirmar com dados de verdade) |

## Provar antes de fazer

- A temperatura de um Ryzen pelo PawnIO, num programa de teste fora do Vitral, comparada com a de outro monitor.
- Uma partida de LoL e uma de CoD com o PawnIO ligado.
- A cadeia de espera num app travado de propósito: ver se ela diz algo útil sem administrador.
- O nome das alças: quantas dão resposta, e em quanto tempo.

## Para decidir

- Se os sensores (parte 7) entram na mesma versão do serviço (parte 6) ou na seguinte.
