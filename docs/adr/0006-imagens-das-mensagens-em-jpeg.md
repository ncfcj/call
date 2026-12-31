# 0006: As imagens das mensagens sobem em JPEG, e o servidor gera outro

Status: aceito (31/12/2026)

Uma imagem de mensagem tem o mesmo risco da foto de perfil ([ADR 0005](0005-foto-de-perfil-em-pixels.md)): vem de
qualquer pessoa e abre no computador de todos da conversa. Lá, a saída foi mandar só os pixels. Aqui isso não
cabe: uma imagem de 9 milhões de pixels tem 27 MB crus, e a mesma em JPEG tem de 1 a 4.

Por isso **o app manda um JPEG, sempre do mesmo tipo**, e o servidor não confia nele:

1. O app abre o PNG, JPEG ou WebP, aplica a rotação da câmera, põe fundo branco no que é transparente e grava um
   JPEG novo. O arquivo escolhido nunca sai do computador.
2. O servidor lê o cabeçalho antes de abrir a imagem: só JPEG comum, com até 4096 px de lado e 9 milhões de pixels.
3. Ele abre, uma imagem por vez, e gera a imagem e a miniatura que os outros recebem. Metadados, e qualquer coisa
   escondida no arquivo, ficam para trás.

O servidor tem um decodificador só, em Rust, lendo dados de estranhos, e não três. **JPEG progressivo é recusado:** ele
obriga a guardar a imagem inteira em coeficientes, o que multiplica a memória, e o nosso app nunca o gera.

**Onde fica:** no Postgres, como os sons (ADR 0002) e as músicas. A imagem some junto com a mensagem, numa transação
só, e não há dois lugares para manter iguais. Em disco, seria preciso outro volume, outra faxina e outro backup. Os
bytes ficam numa tabela à parte (`message_image_files`), que o backup diário leva vazia.

**Dois pedidos:** a imagem sobe primeiro e ganha um id, e a mensagem leva os ids. Uma falha no meio não perde a mensagem,
e a imagem que ninguém usou some em 1 hora.

**O custo:** a imagem é comprimida duas vezes, com uma perda pequena; transparência e animação não passam; e todo app
novo (o Android) precisa abrir e reduzir a imagem ele mesmo. No servidor, cada imagem do tamanho máximo leva cerca de
0,6 s de um núcleo.

**Quando rever:** se as imagens passarem de alguns GB, ou se o Call for para mais de um servidor, elas pedem um
armazenamento de objetos.
