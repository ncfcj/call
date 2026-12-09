# Instalador assinado, sem o aviso de "Editor desconhecido" do SmartScreen

Status: needs-triage
Prioridade: média (7; importante, não urgente) — tira o aviso do SmartScreen de quem instala; tem o custo do certificado
Depende de: nada (independente das funcionalidades; pode vir antes da Fase 6)
Bloqueia: nada, mas facilita o teste de aceite da 5c (cinco pessoas instalando)

## Objetivo

Hoje o instalador (`call-desktop_X.Y.Z_x64-setup.exe`) não tem assinatura de código
(Authenticode). Ao abrir, o Microsoft Defender SmartScreen mostra "O Windows protegeu o computador"
com **Editor: desconhecido**, e a pessoa precisa clicar em "Mais informações" e "Executar assim
mesmo". O objetivo é que o instalador e o `call-desktop.exe` saiam assinados com um certificado
confiável pelo Windows, mostrando um editor com nome, e que o aviso pare de aparecer.

## O que dá e o que não dá

- **Nenhum certificado tira o aviso no primeiro dia.** O SmartScreen decide pela **reputação**,
  que se acumula por certificado conforme o arquivo é baixado e executado sem problema. Desde 2024,
  nem o certificado EV dá reputação imediata. Com assinatura, o aviso some depois de algumas
  centenas de instalações (o número não é publicado); até lá, ele mostra o **nome do editor** em
  vez de "desconhecido".
- **A reputação fica com o certificado**, não com o arquivo. Por isso todas as versões precisam
  ser assinadas com o mesmo certificado, e trocar de certificado (ou de fornecedor) zera a
  reputação.
- A assinatura do atualizador (minisign, `UPDATER_PRIVATE_KEY`) continua: ela protege o
  download do atualizador e não tem relação com o SmartScreen.

## Caminhos (decidir na triagem)

| Caminho | Custo aproximado | Serve para pessoa física no Brasil? | Assinar no CI |
| --- | --- | --- | --- |
| **Certum Open Source Code Signing, na nuvem (SimplySign)** | o mais barato entre os certificados (dezenas de euros por ano; conferir o preço atual) | Sim, para projeto de código aberto (o repositório é público) | Difícil: o acesso pede um código do app SimplySign no celular. Há uma ferramenta não oficial (`ssign`); o mais seguro é assinar à mão a cada release |
| **Certificado OV de uma CA com HSM na nuvem e API (ex.: SSL.com eSigner, DigiCert KeyLocker)** | algumas centenas de dólares por ano | Sim | Sim, com action oficial no GitHub e um segredo no repositório |
| **Azure Artifact Signing** (antigo Trusted Signing), da Microsoft | ~US$ 10 por mês | **Não**: pessoa física só nos EUA e no Canadá; empresa só em alguns países | Sim, com action oficial |
| **Microsoft Store** | conta de desenvolvedor | Sim | A Store assina o pacote. Muda a distribuição (MSIX) e conflita com o atualizador próprio: fica para uma decisão maior, não para esta spec |
| **Sem certificado** | zero | — | Mandar cada release para análise da Microsoft (Windows Defender Security Intelligence) ajuda pouco e não mostra editor |

Recomendado: **Certum Open Source na nuvem**, assinando à mão a cada tag, enquanto o app tem
poucas pessoas. Se as releases ficarem frequentes, passar para um OV com API no CI (mas trocar de
certificado zera a reputação, então vale decidir antes de acumular instalações).

Desde 2023, a chave privada de qualquer certificado de assinatura de código tem que ficar num
hardware (token ou HSM na nuvem). Não existe mais o arquivo `.pfx` para guardar num segredo do
GitHub.

## Escopo inicial

- Assinar com Authenticode (SHA-256, com carimbo de tempo de um servidor RFC 3161 da CA, para a
  assinatura continuar válida depois que o certificado vencer):
  1. o `call-desktop.exe`, **antes** de entrar no instalador;
  2. o instalador `*-setup.exe`, **antes** de gerar o `.sig` do minisign (assinar depois mudaria
     o arquivo e quebraria a verificação do atualizador).
- O `cargo-packager` aceita um comando de assinatura do Windows na configuração
  (`[package.metadata.packager.windows]`, conferir o nome exato na versão 0.11.8) e o roda nos
  binários e no instalador na ordem certa. Se a assinatura for manual, o `release.yml` ganha um
  passo de espera, ou a release é gerada localmente por um script.
- O `publisher` do `desktop/Cargo.toml` (hoje "Call") passa a ser o nome do certificado (o que a
  CA validou), para o instalador e o Painel de Controle mostrarem o mesmo editor do SmartScreen.
- Um passo no `release.yml` confere a assinatura (`signtool verify /pa /v` ou
  `Get-AuthenticodeSignature`) e falha a release se o arquivo não estiver assinado.

## Pontos de atenção

- **Validação da identidade.** A CA confere documento e, no caso do OV, dados de contato. Leva de
  dias a semanas. O nome que aparece no SmartScreen é o validado (pessoa física: o nome civil). É
  uma decisão de privacidade: o nome fica público em todo instalador.
- **Segredos.** Usuário, senha e TOTP da conta de assinatura ficam só nos segredos do GitHub
  Actions (ou só na máquina de quem assina), nunca no repositório. Revogar se vazarem.
- **Kaspersky e outros antivírus.** A assinatura também reduz falso positivo de antivírus, mas não
  zera. Conferir com o Kaspersky da máquina de build.
- **Renovação.** O certificado vence (1 a 3 anos). Renovar com a **mesma** identidade mantém a
  reputação na maioria das CAs; anotar a data no `README` e lembrar antes de vencer.
- **Custo recorrente.** Entra na tabela de custos do `Plano de MVP.md`.
- **Atualização automática.** O instalador assinado roda pelo atualizador igual ao de hoje; a
  primeira versão assinada chega a quem já tem o app sem aviso nenhum (o atualizador não passa
  pelo SmartScreen do navegador).

## Possíveis impossibilidades

Tirar o aviso já na primeira versão assinada: não dá com nenhum certificado hoje. O que se ganha
na hora é o nome do editor; o aviso some com a reputação.

## Muda o que já existe

- `release.yml`: passos de assinatura e de verificação; segredos novos.
- `desktop/Cargo.toml`: configuração de assinatura do `cargo-packager` e o `publisher`.
- `scripts/teste-instalador.ps1`: passa a conferir que o instalador e o executável instalado estão
  assinados e com o editor certo.

## Plano de testes

Automatizados (no `release.yml`): a release falha se o `*-setup.exe` ou o `call-desktop.exe`
dentro dele não estiver assinado, se a assinatura não tiver carimbo de tempo, ou se o `.sig` do
minisign não bater com o instalador já assinado.

Funcional (`scripts/teste-instalador.ps1`, também no Windows Sandbox com `-Sandbox`): baixar o
instalador da release pelo navegador, abrir e ver o SmartScreen mostrar o editor com nome (ou não
aparecer); nas propriedades do arquivo, aba "Assinaturas digitais", ver o certificado válido;
instalar e abrir; um app antigo se atualiza para a versão assinada sozinho.

Regressão: `scripts/teste-instalador.ps1` e a atualização automática da 5b continuam iguais.

## Referências

- [Opções de assinatura de código para apps do Windows (Microsoft Learn)](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
- [Artifact Signing: início rápido e requisitos (Microsoft Learn)](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart)
- [Certum Open Source Code Signing na nuvem](https://shop.certum.eu/open-source-code-signing-on-simplysign.html)
- [SSL.com eSigner com GitHub Actions](https://www.ssl.com/how-to/cloud-code-signing-integration-with-github-actions/)
