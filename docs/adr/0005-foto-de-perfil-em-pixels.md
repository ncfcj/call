# 0005: A foto de perfil sobe em pixels, e o servidor gera o JPEG

Status: aceito (31/12/2026)

Uma pessoa escolhe a imagem, e todos que a veem abrem essa imagem no próprio computador. Um arquivo de imagem é o
jeito clássico de atacar quem o abre: decodificadores já tiveram falhas graves, um arquivo pequeno pode virar
gigabytes na memória, e uma foto de celular traz o lugar em que foi tirada.

Por isso **nenhum arquivo sai do computador de quem escolhe**. O app abre a imagem (com limites), a pessoa recorta, e
sobem só os pixels: 256 x 256 em RGB, sempre 196.608 bytes. O servidor confere o tamanho e gera ele mesmo o JPEG que
os outros recebem. Não há formato para fingir, metadado para vazar nem decodificador no servidor. Quem recebe ainda
abre só JPEG de 256 x 256, com limite de memória.

A alternativa era a da spec antiga: mandar o PNG, JPEG ou WebP e o servidor decodificar, validar e gerar outro. É o
costume na web, onde o cliente não é nosso, mas põe três decodificadores a ler dados de estranhos no servidor.

**Onde fica:** na coluna `users.avatar`, no Postgres, como os sons (ADR 0002). São uns 10 KB por pessoa, entram no
backup de todo dia, e trocar ou apagar a foto é uma linha só. Em disco, seriam dois lugares para manter iguais.

**O banner** segue a mesma decisão: 768 x 256 em RGB, sempre 589.824 bytes, na coluna `users.banner`, uns 40 KB depois de
pronto.

**Quem vê** a foto, o banner e o resto do perfil: a própria pessoa, os amigos, quem está num grupo com ela, quem tem uma conversa
privada com ela e quem recebeu um pedido de amizade dela. Para os outros, a rota responde 404, igual a uma foto que
não existe. Cada troca gera um id novo, e o antigo para de funcionar.

**O custo:** o envio tem 192 KB, mais que um JPEG do mesmo tamanho, e todo app novo (o Android) precisa abrir e
recortar a imagem ele mesmo. Uma foto animada não é possível sem rever esta decisão.
