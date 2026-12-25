# 16. Casos reais

Cada um com a pergunta que deixa para nós. Os códigos levam à fonte na [bibliografia](bibliografia.md).

## Software entregue às pessoas

**Notepad++, 2025** [I5]. Invadiram a hospedagem do site em junho. Pedidos de atualização de alguns alvos eram desviados para um servidor
do atacante, e o atualizador não conferia a autenticidade do que baixava. O acesso, por credenciais internas, durou até dezembro.
*Pergunta: se o nosso servidor de releases for tomado hoje, o app instala o que vier?*

**AnyDesk, 2024** [I6]. Sistemas de produção invadidos. Revogaram certificados, forçaram a troca de senhas e soltaram nova versão com outro
certificado. *Pergunta: quanto tempo levamos para trocar a chave de assinar?*

**xz, 2024** [I4]. Um colaborador ajudou por dois anos, virou mantenedor e pôs uma porta dos fundos que atingia o SSH. O gatilho estava só no **pacote**
da release, não no repositório. Um engenheiro achou porque o login ficou meio segundo mais lento. *Pergunta: o que publicamos é gerado do que está no
repositório?*

## Dependências

**crates.io, agosto de 2026** [I1]. Três crates conhecidos ganharam versão nova que puxava o falso `proc-macro1`. O programa rodava ao
**compilar**. Cerca de uma hora e meia no ar. *Pergunta: quantas horas depois de publicada uma versão entra no nosso build?*

**axios, março de 2026** [I3]. O mantenedor foi chamado para uma reunião falsa, viu um "erro do Teams" e instalou o conserto. O segundo fator não
ajudou: roubaram a sessão já aberta. *Pergunta: a máquina que publica é a mesma que entra em reunião com desconhecido?*

**TanStack, maio de 2026** [I2]. Pacotes maliciosos saíram pela esteira verdadeira, com atestado válido. *Pergunta: quem consegue mudar o que a
esteira executa?*

## Servidor

**Equifax, 2017** [I8]. Correção do Struts disponível havia meses e não aplicada. Um certificado vencido havia 19 meses cegava a inspeção. Senhas em
texto puro abriram dezenas de bancos. 148 milhões de pessoas, ~77 dias lá dentro. *Pergunta: quem recebe o aviso de falha, e quem percebe que o
alarme parou?*

**Capital One, 2019** [I9]. SSRF chegou ao serviço de metadados da nuvem, que entregou credencial com poder demais. *Pergunta: do contêiner exposto,
que endereços internos respondem?*

**Heartbleed, 2014.** O OpenSSL acreditava no tamanho que o pacote dizia ter e devolvia memória vizinha, com chaves. *Pergunta: em que lugar
usamos um tamanho anunciado por estranho?*

**Log4Shell, 2021.** Escrever um texto no log fazia o servidor buscar e executar código. Levou semanas para as empresas descobrirem **onde** usavam a
biblioteca. *Pergunta: em quanto tempo sabemos se usamos a versão X do crate Y, e em qual release?*

**HTTP/2 Rapid Reset, 2023, e MadeYouReset, 2025** [I12]. O ataque usava o protocolo como descrito: abrir e cancelar. *Pergunta: quando o cliente
desiste, o trabalho para?*

## Conversa e voz

**Discord, 2020** [I11]. Um XSS num conteúdo embutido, somado a uma janela Electron sem isolamento, dava execução de código no PC. Falhas parecidas
foram achadas depois em outros apps com a mesma base. *Pergunta: existe HTML de estranho em algum lugar do app?*

**Discord e a empresa de atendimento, 2025** [I7]. ~70 mil fotos de documentos, usadas para provar idade, vazaram por um **fornecedor** de
suporte. *Pergunta: precisamos mesmo guardar isto? Quem mais tem cópia?*

**WebRTC, 2023 e 2024** [I10]. Um único pacote forjado, no momento certo, impedia a chamada em servidores conhecidos. *Pergunta: aceitamos
início de criptografia de qualquer endereço?*

## O que se repete

1. A entrada foi **conhecida e simples**: correção não aplicada, conta sem fator forte, pessoa enganada.
2. O estrago veio do **alcance** depois da entrada: poder demais, segredo à mão, rede aberta.
3. O tempo até perceber foi de **semanas ou meses**, salvo nos pacotes, que muita gente olha.
4. Havia uma segunda barreira **no papel**: certificado vencido, conferência desligada, alarme sem dono.
5. Dado que não existia não vazou.

## Como estudar um caso novo

Em 15 minutos: como entrou, o que alcançou, quanto tempo ficou, o que avisou, **qual a nossa versão disto**. Prefira o relato de quem foi atacado ou
de quem investigou; notícia do primeiro dia costuma errar números. Se a resposta da última pergunta for "temos o mesmo problema", ela vai em
particular ao dono, não para este arquivo.
