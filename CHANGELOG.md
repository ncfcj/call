# Novidades do Call

Uma seção por versão do app desktop, de até 5 itens de uma linha, escritos para quem usa: o que
mudou, sem detalhe técnico. Cada PR que sobe a versão acrescenta a sua linha na seção dela. A
release (`.github/workflows/release.yml`) publica a seção da versão do `Cargo.toml` e falha se ela não
existir.

## 0.37.1

- Endereços escritos sem https://, como google.com ou twitch.tv/canal, agora também viram link nas conversas.

## 0.37.0

- Links nas conversas: clique para abrir no navegador, ou use o botão direito para copiar. Se o link leva a um site diferente do que aparece escrito, o Call mostra o de verdade antes de abrir.
- Troque os seus nomes em Configurações > Conta: o nome que aparece nas conversas, o @ e o login com que você entra. O nome novo aparece na hora para todos. O @ pode mudar uma vez a cada 30 dias, e o antigo fica guardado por esse tempo, para ninguém se passar por você.
- Criar a conta ficou mais curto: ela começa com o nome igual ao @, e você troca quando quiser.
- Edite e apague as suas mensagens: pare o mouse numa mensagem sua e use o lápis ou a lixeira que aparecem à direita. Todos veem a mudança na hora. A editada ganha a marca "editada", e a apagada some com as imagens.

## 0.36.0

- Imagens nas conversas: mande até 4 por mensagem nos canais, nas salas e nas conversas privadas. Use o botão ao lado do campo, cole com Ctrl+V ou arraste para a janela. Clique numa imagem para ver inteira, ampliar com a roda do mouse e salvar.
- Ícone novo: um C feito das barras que aparecem quando alguém fala.
- O vídeo do YouTube voltou a aparecer no painel Música: em alguns PCs, ele tocava com a imagem toda preta.

## 0.35.0

- O Call agora fica ao lado do relógio do Windows. Fechar no X só esconde a janela, e as mensagens e chamadas continuam chegando: um clique no ícone traz o Call de volta, e o botão direito nele tem "Fechar o Call". Prefere o X como antes? Mude em Configurações > Notificações. E abrir o Call de novo traz a janela que já existe, em vez de abrir outra.
- Transmitindo a tela ou uma janela, uma barra no alto dela troca a qualidade e o que você transmite, ou para a transmissão, sem abrir o Call. Ela some sozinha: para ver de novo, pare o mouse no alto da tela.
- Na sala, o botão direito numa pessoa agora mostra, além dos volumes, as mesmas opções da lista de membros: ligar, enviar mensagem, adicionar amigo e o que o seu cargo permite moderar.
- O vídeo do YouTube agora toca dentro do painel Música, junto da fila e dos controles. Com o painel fechado, ele fica pequeno no pé da lista de grupos. O botão Esconder tira o vídeo e o som dele, só para você.
- Perfil: em Configurações > Perfil, escolha uma foto e um banner, e conte algo sobre você, os seus jogos favoritos e o seu nome na Steam. Clicar em alguém abre o cartão dessa pessoa, com atalhos para mandar mensagem, ligar ou adicionar como amigo. Parar o mouse nela já mostra um resumo. No seu status, escolha entre Disponível, Ausente, Ocupado e Invisível, clicando no seu nome, embaixo da lista. Em Ocupado, as mensagens novas não tocam som, e as ligações continuam tocando. Em Invisível, os outros veem você offline.

## 0.34.0

- Sua conta agora tem e-mail: para entrar num aparelho novo, além da senha, o Call pede um código que chega nele, e outro código troca a senha esquecida. Quem já está dentro continua dentro, e só precisa dizer o e-mail uma vez.
- Em Configurações > Conta: troque a senha e o e-mail, e veja em quais aparelhos a conta está aberta, para sair de qualquer um deles. O Call não tira mais você da conta sozinho: só depois de um ano sem abrir o app.
- Música na sala: o botão Música, na barra da chamada, toca para todos os arquivos que vocês adicionam ao grupo, com fila e volume só seu. Em teste, o link de um vídeo do YouTube abre para a sala ver e ouvir junta.
- Controle remoto: dá para pedir e oferecer o controle também quando a pessoa transmite só uma janela. No computador controlado, o aviso some sozinho, volta ao encostar o mouse no alto da tela e já troca a qualidade e o que você transmite, sem abrir o Call nem encerrar o controle. E, ao escolher o que transmitir, a qualidade mostra a resolução de verdade (1440p, 4K).
- Atualizar quando quiser: em Configurações > Sobre, um botão procura a versão nova, baixa, instala e abre o Call de novo. Durante uma chamada, ele só baixa, e o Call não reinicia.

## 0.32.1

- Controle remoto: o que você digita depois de clicar na imagem sai no computador controlado, com acentos e atalhos. O Push-to-Talk continua valendo no seu.
- Convidar ficou mais fácil de achar: além da página da sala, há um + ao lado do nome do grupo e o botão no topo dos canais de texto e no menu do botão direito do grupo, para o dono e os moderadores.
- Transmitir a tela inteira agora pode levar o som do computador: quem assiste ouve o jogo, o vídeo ou a música. O som da própria chamada fica de fora, para ninguém ouvir a própria voz de volta.
- Janela nova para escolher o que transmitir: telas e janelas numa lista só, com a imagem grande e ao vivo do que a sala vai ver antes de ir ao ar. O som já vem marcado, e o botão diz se você vai transmitir com ou sem ele.

## 0.32.0

- Volto logo: na chamada de um servidor, o botão da caneca fecha o seu microfone e mostra a todos que você está ausente, e há quanto tempo. Clique de novo, ou ligue o microfone, para voltar.
- Se você esquecer do botão, depois de 10 minutos sem mexer no computador nem falar você aparece como ausente sozinho, e volta ao mexer em algo. Dá para desligar em Configurações > Notificações.
- Visual novo no app inteiro, com cores, letras e ícones próprios, e um tema claro em Configurações > Aparência. O servidor agora se chama grupo, e o canal de voz, sala.
- Grupos, salas e canais ficam numa lista só, e os controles da chamada, na barra de cima, à vista em qualquer tela. Ctrl+K vai direto para uma sala, um canal ou uma pessoa.
- Clicar numa sala mostra quem está nela antes de entrar, e dá para entrar já mudo. A conversa da sala abre ao lado.

## 0.31.0

- Quadro de áudios: na chamada de um servidor, o botão da nota musical abre sons curtos que tocam para todo mundo do canal, e aparece quem tocou.
- Qualquer membro adiciona áudios de até 5 segundos em Configurações > Servidor. Quem adicionou, o dono e os moderadores autorizados renomeiam e apagam.
- O volume do quadro é só seu: abaixe ou zere no próprio quadro ou em Configurações > Áudio.

## 0.30.1

- Pequenos ajustes internos do app no Windows.

## 0.30.0

- Controle remoto: quando quem controla clica numa janela de administrador, que não responde, a faixa no alto da tela avisa e oferece Liberar, sem precisar encerrar e começar de novo.
- A voz dos outros se ajusta à internet de cada um: chega um pouco mais cedo quando a conexão é boa e picota bem menos no Wi-Fi ruim ou no 4G.

## 0.29.0

- As mensagens não lidas valem para todos os seus aparelhos: o que você lê num PC ou no celular deixa de aparecer como novo nos outros. Os canais de servidor também mostram o que chegou com o app fechado.
- A tela que você transmite sai no instante em que muda e vai direto da placa de vídeo para o codificador, sem passar pelo processador: menos atraso para quem assiste e menos peso no seu PC. A imagem ficou mais nítida, principalmente jogos em 1080p e 720p, e o som da tela não fica mais atrasado depois de um engasgo da internet nem racha quando está alto.
- Quando o servidor do Call reinicia para atualizar, a chamada continua: a voz, a tela e a câmera não param mais.
- Transmitir a tela pesa menos: sem ninguém assistindo, o app não gasta a placa de vídeo nem a internet, e uma janela minimizada não ocupa mais um núcleo inteiro do processador. Trocar de tela ou de janela no meio da transmissão não a derruba se a nova não abrir, e desistir logo no começo não deixa mais uma tela carregando para sempre nos outros.

## 0.28.1

- A tela dos outros abre logo, em vez de ficar carregando para sempre, também quando a pessoa para e volta a transmitir.
- Perder alguns pacotes no caminho não derruba mais a nitidez nem trava a imagem: o que se perde é reenviado na hora.
- Se a conexão com o servidor de voz cair, o app tenta voltar para a chamada por até 10 minutos, em vez de 2.

## 0.28.0

- Um som curto toca quando chega mensagem nova, privada ou de um canal, se você não estiver com a conversa aberta na tela. Dá para desligar cada um em Configurações > Notificações. O aviso de não lida aparece também nos servidores que você ainda não abriu.
- Controle remoto: assistindo a uma tela inteira, clique em "Pedir controle" e use o mouse e o teclado de lá; quem compartilha permite a cada vez, escolhe se inclui os programas de administrador e corta quando quiser, pela faixa no alto da tela ou com Ctrl+Alt+Shift+F11.
- Assistindo a uma tela, o app mostra ao lado do nome quantos milissegundos ela está atrasada, se quem transmite também tem esta versão.
- A tela e a câmera se ajustam à internet na hora, em vez de atrasar cada vez mais: se a sua não aguenta, a imagem perde nitidez; se só a de quem assiste não aguenta, só essa pessoa vê menos quadros. Assistir usa a placa de vídeo, quando ela decodifica H.264, e uma falha curta do Wi-Fi não faz mais a imagem engasgar.
- A chamada mostra há quanto tempo está em andamento, na privada e nos canais de voz (nestes, mesmo para quem está fora). O seu bloco e a sua foto ficam com a borda verde enquanto você fala, e a foto dos outros também acende na hora.

## 0.27.1

- A câmera e a tela dos outros não ficam mais travadas num quadro: se a imagem se perde no caminho, o app pede de novo até ela voltar.

## 0.27.0

- A voz, a tela e a câmera passam a ir só pelo Nexus: a opção do LiveKit saiu de Configurações > Voz.
- A tela e a câmera usam o codificador de vídeo da placa (NVIDIA, AMD ou Intel) quando ela tem um, e a captura da tela é convertida na placa: menos CPU e menos atraso.
- Você só baixa a tela de quem está assistindo, o que economiza a sua internet.
- Trocar o microfone ou a saída no meio da chamada vale na hora.
- Se você entrar na chamada por outra janela ou for tirado dela, o app avisa o motivo.

## 0.26.2

- Textos mais fáceis de ler: os botões verde e vermelho ficaram mais escuros, o cinza dos textos atenuados ficou mais claro e os títulos das seções deixaram de ser todos em maiúsculas.
- O canal com mensagem nova aparece em negrito, no lugar do ponto ao lado do nome.

## 0.26.1

- A câmera vai na qualidade nativa da webcam, como a tela: o maior tamanho no maior fps que ela aguenta.
- A sua própria câmera aparece fluida (antes a prévia ficava limitada a 15 fps).
- A câmera fica mais fluida para os outros: a captura não espera mais o codificador.

## 0.26.0

- Chamada de vídeo: ligue a câmera pelo botão novo na barra da chamada, nos canais de voz e na chamada privada.
- A câmera de cada pessoa aparece no bloco dela na chamada; a sua aparece espelhada, como num espelho.
- Clique na câmera de alguém para ampliar, e clique de novo (ou no X) para voltar aos blocos.
- Na lista de canais, um ícone de câmera mostra quem está com ela ligada.
- A câmera funciona pelo Nexus (o padrão) e pelo LiveKit, e volta sozinha se a conexão piscar.

## 0.25.0

- A voz e a tela passam a ir pelo Nexus, o nosso servidor de mídia. O LiveKit continua como opção em Configurações > Voz (a câmera, por enquanto, só nele).
- Dá para compartilhar a tela pelo Nexus, com o som da janela.
- No Nexus, a voz ficou bem mais nítida (cerca de 200 kbps por pessoa falando) e ganhou cancelamento de eco e de ruído, com a mesma escolha de ruído do LiveKit.
- A chamada pelo Nexus não cai mais sozinha depois de 2 minutos, e se a conexão piscar o app volta para a sala sozinho, com a sua tela.

## 0.24.2

- Em Configurações > Voz, dá para escolher o servidor de voz: o LiveKit de sempre ou o Nexus, o nosso, ainda em teste.
- No Nexus, a voz chega nítida e gasta menos de 50 kbps por pessoa falando, mesmo em redes que perdem pacotes.

## 0.24.1

- Em teste: uma voz nova, pelo nosso próprio servidor de mídia, ligada só para quem põe `voz=nexus` no config.txt. Para todo mundo, nada muda.

## 0.24.0

- Quem assiste à sua tela vê sempre a resolução que você transmite: saiu a escolha de resolução de quem assiste.
- Transmitir e assistir gastam menos memória e menos CPU: a imagem vai direto para a placa de vídeo, sem converter cada quadro no processador.
- A prévia da sua própria transmissão atualiza a 15 quadros por segundo, para não pesar no seu PC.

## 0.23.3

- Assistir à tela de alguém fica em 1080p a 30 quadros por segundo, sem cair para uma imagem pequena e travada depois de alguns segundos (a correção é no servidor de voz).
- Enquanto você transmite ou assiste, o app anota no log.txt quanta memória está usando, para achar um consumo exagerado se ele voltar.

## 0.23.2

- O Call deixa de pedir ao Windows o modo de chamada no áudio, que abaixava o som do jogo e dos outros apps. Se ainda abaixar com você, mande o log.txt: o app agora anota quando o Windows faz isso.

## 0.23.1

- Assistir à tela de alguém gasta menos o seu computador: na resolução "Automática", chega a do tamanho em que a tela aparece na sua janela, e a maior só na tela cheia.

## 0.23.0

- O nome de login agora é separado do seu @: só você sabe o login, e os outros veem o nome de usuário.
- Quem já tinha conta continua entrando com o mesmo nome de sempre, que virou o login, e ganhou um @ novo com 4 números.

## 0.22.2

- Na chamada, o som do jogo e dos outros apps não fica mais baixo: desde a 0.21.1, o Windows os abaixava em 80% enquanto o Call estava aberto na voz.

## 0.22.1

- Todos os microfones e saídas do Windows voltam a aparecer na aba Áudio: desde a 0.21.1, os últimos da lista sumiam, e com um ou dois dispositivos não sobrava nenhum.

## 0.22.0

- Assistindo à tela de alguém, escolha a resolução no botão ao lado de "Parar de assistir": a do host ou uma menor, que pesa menos na sua rede. "Automática" deixa a melhor que a conexão aguentar.
- O botão mostra a resolução que está chegando de verdade.

## 0.21.2

- Compartilhar a tela nunca transmite acima da resolução dela: uma tela 1440p em "4K" sai em 1440p, sem gastar a rede de um 4K.
- No diálogo de compartilhar, os nomes compridos das janelas terminam em "..." e aparecem inteiros ao passar o mouse.

## 0.21.1

- A chamada passa a tocar em qualquer saída de som do Windows, inclusive as configuradas em 192 kHz, que antes ficavam mudas.

## 0.21.0

- Cancelamento de ruído em Configurações > Áudio: o Avançado, ligado por padrão, tira do seu microfone o teclado, o ventilador e outros ruídos; o Padrão é o filtro de antes.
- Se o computador não der conta do Avançado, o app volta sozinho para o Padrão e avisa.

## 0.20.0

- Um som curto toca quando alguém entra ou sai da sua sala de voz: o padrão de entrada sobe, e o de saída desce.
- Escolha o seu próprio som de entrada e de saída, de até 3 segundos, em Configurações > Áudio. Todos ouvem, em qualquer servidor.
- Um botão ao lado de cada canal de voz abre o chat dele sem entrar na chamada.

## 0.19.0

- Escreva uma observação no convite ao gerar, para lembrar para quem ele é.
- Gerar um convite já copia o código, e o aviso verde mostra o código por 30 segundos.
- Clicar fora de um diálogo não o fecha mais; feche com Esc ou com o botão dele.
- O botão Convites criados mostra os convites ativos, com copiar e revogar, e o histórico dos últimos 30 dias, com o vencimento, os usos que restam e a observação.

## 0.18.1

- Esc, ou um clique fora do diálogo, fecha o diálogo aberto, um por vez; o Esc também fecha os menus e a tela cheia.
- As restrições do canal e o adicionar servidor abrem por cima do app, como os outros diálogos.

## 0.18.0

- Compartilhe a sua tela inteira ou uma janela numa chamada, escolhendo pela miniatura, e leve junto o som da janela se quiser.
- Quem está compartilhando ganha o selo AO VIVO; clique nele, ou em "Assistir à transmissão" no menu da pessoa, para assistir (de fora da voz, você entra no canal), e ponha em tela cheia.
- O canal de voz ganha uma página como a da chamada com amigos: um bloco por pessoa, com a prévia da sua tela, e o chat do próprio canal embaixo.
- Escolha a qualidade da transmissão, de 480p a 4K em até 60 fps, e troque a qualidade ou o que transmite sem parar, pelo botão da sua transmissão.
- Ajuste o volume do som da transmissão de alguém separado do volume da voz, e use os controles da chamada na tela cheia (eles somem sozinhos).

## 0.17.2

- O Call passa a usar o endereço próprio, callserver.com.br. Quem já estava conectado continua conectado.

## 0.17.1

- O servidor se recusa a subir na internet sem o código de convite para criar conta, também fora do Render.

## 0.17.0

- Na chamada com um amigo, clique com o botão direito na foto dele para ajustar o volume da voz dele, como nos canais de voz.
- A área da chamada ocupa dois terços da tela, com blocos maiores e os controles embaixo, e pode ser arrastada para cima ou para baixo pela borda.
- Em chamada com um amigo, um telefone verde na barra da esquerda leva direto para a chamada; clicar em "Voz conectada" leva à chamada ou ao servidor da voz.
- Uma linha separa Amigos dos servidores na barra da esquerda.

## 0.16.0

- Ligue para um amigo pelo telefone da conversa ou pelo "Ligar" do menu do botão direito, e atenda ou recuse quando ele ligar, também por teclas que você escolhe.
- Em chamada, a conversa mostra vocês dois em blocos e os controles em ícones, com as mensagens embaixo; a chamada perdida e a finalizada ficam registradas na conversa.
- A chamada recebida toca um som, que você pode trocar por um áudio seu (o .ogg do Discord também serve), e traz o Call para cima dos outros apps (dá para desligar).
- Uma voz por vez: atender ou ligar sai do canal de voz, e entrar num canal de voz desliga a chamada.
- "Sair do servidor" fica no menu do ícone e nas Configurações; o dono escolhe quem fica com o servidor antes de sair.

## 0.15.0

- O servidor já faz chamadas de voz privadas entre amigos. O botão de ligar chega ao app na próxima versão.

## 0.14.1

- O título "Amigos" não muda mais de cor ao passar o mouse nem quando a tela de pedidos está aberta.

## 0.14.0

- Mensagens não lidas: cada amigo mostra quantas chegaram, e o ícone de Amigos mostra o total, com os pedidos recebidos.
- O ícone do Call na barra de tarefas mostra quantas mensagens privadas você não leu.
- Servidor com canal não lido ganha um ponto no ícone.
- Em Configurações, aba Notificações, dá para desligar cada um desses avisos.
- As não lidas continuam contadas depois de fechar e abrir o app.

## 0.13.0

- Mensagens privadas: clique num amigo em Amigos para conversar só com ele.
- A lista de mensagens diretas fica na ordem da última mensagem, a mais recente em cima.
- Na conversa, aparece quando o amigo está digitando.
- Desfeita a amizade, a conversa continua lá para ler, mas ninguém manda mais.

## 0.12.0

- Amigos: o primeiro ícone da barra da esquerda abre os amigos na coluna dos canais, com quem está online destacado, e os pedidos no meio.
- Peça amizade pelo "+" ao lado de Amigos ou pelo botão direito em alguém de um servidor; a outra pessoa aceita ou recusa.
- Um ponto vermelho no ícone de Amigos avisa que chegou um pedido.
- Desfazer uma amizade e cancelar um pedido ficam no botão direito.
- Os links clicáveis viraram botões.

## 0.11.0

- O Call se atualiza sem abrir a janela do instalador: baixa a versão nova enquanto você usa e reabre sozinho já atualizado.
- Com a versão nova baixada, a faixa do topo oferece "Reiniciar para atualizar", que espera a chamada acabar.
- Fechando o app com a versão nova baixada, ela é instalada na saída, e a próxima abertura já vem atualizada.
- Se uma atualização não terminar, o app avisa na abertura seguinte e deixa tentar de novo ou continuar sem atualizar.

## 0.10.0

- Nas Configurações, aba Áudio, o "Modo de entrada": sempre aberto, detecção de voz ou apertar para falar.
- Na detecção de voz, o microfone só transmite acima de uma barra de sensibilidade, com um medidor ao vivo; o teclado e o ruído ficam de fora. Ela pode se ajustar sozinha ao ruído do ambiente.
- O botão "Testar microfone" deixa você se ouvir, já com a sensibilidade escolhida.
- Quem já usava o app continua como antes: microfone sempre aberto, ou apertar para falar se tinha tecla.

## 0.9.1

- O servidor limita quantos avisos por segundo cada conta manda pela conexão em tempo real, para um app com defeito não deixar o serviço lento para todos.

## 0.9.0

- O código de convite fixo de cada servidor deixou de valer: para entrar, só um convite gerado pelo dono ou por um moderador, no botão Convite.

## 0.8.0

- No app desktop, o botão direito no ícone de um servidor abre as opções dele: configurações, sair ou, para o dono, excluir, sempre com confirmação.
- As Configurações abrem maiores, por cima do app; na aba Servidor, a transferência e a moderação abrem em diálogos com busca por nome.
- O dono pode passar o servidor para outro membro; quem era dono vira membro comum.
- Convites novos: o dono e os moderadores geram, no botão Convite, um convite de uso único ou com prazo e número de entradas.
- A lista de membros se atualiza sozinha quando alguém entra ou sai, e a barra de canais, os menus e os avisos ganharam visual novo.

## 0.7.0

- No app desktop, o botão direito num canal de texto abre as Restrições: marque quem não escreve ou não modifica ali, por cargo ou por pessoa.
- Num canal onde você não pode escrever, a caixa de mensagem fica desligada e avisa, e muda na hora quando a restrição muda.

## 0.6.0

- No app desktop, o botão direito num membro mostra o que você pode fazer com ele: expulsar, dar ou tirar timeout e, para o dono, nomear ou destituir moderador.
- A lista de membros mostra quem é dono e moderador, e quem está de timeout, com o prazo.
- Na chamada, quem pode vê "Remover da chamada" no menu do botão direito de uma pessoa.
- O dono liga e desliga o que os moderadores podem fazer na nova aba Moderação das Configurações.
- De timeout, a caixa de mensagem e a entrada na voz ficam desligadas, com o prazo.

## 0.5.0

- O dono, e os moderadores que ele liberar, podem impedir um cargo ou uma pessoa de escrever num canal de texto; ler continua liberado.

## 0.4.0

- O dono, e os moderadores que ele liberar, podem dar timeout de 5 min, 1 h, 1 dia ou 1 semana: a pessoa continua lendo, mas não escreve nem entra na voz.
- O dono, e os moderadores que ele liberar, podem tirar alguém da chamada de voz.

## 0.3.1

- O servidor só atende o app desktop e o app web, e recusa pedidos vindos de outros sites.

## 0.3.0

- O dono, e os moderadores que ele liberar, podem expulsar alguém do servidor.

## 0.2.0

- O dono de um servidor pode nomear moderadores (as ações de moderação chegam nas próximas versões).

## 0.1.7

- Na primeira abertura depois de atualizar, o Call mostra as novidades da versão.

## 0.1.6

- Sem chiado ao desmutar ou apertar o Push-to-Talk.
- Quando sai uma versão nova, o Call mostra o que mudou enquanto atualiza.
- "Ver novidades" no aviso de versão nova, com o app aberto.
- A janela tem um tamanho mínimo, para nada sumir quando ela encolhe.
- Quem está na voz aparece com uma bolinha, que acende em quem fala.

## 0.1.5

- O microfone e o fone salvos funcionam de cara ao entrar na voz.
- Aviso "Seu áudio não sai" quando os outros não te ouvem.
- Log em %APPDATA%\Call\log.txt, para mandar quando algo der errado.
