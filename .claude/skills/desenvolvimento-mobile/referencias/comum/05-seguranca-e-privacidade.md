# Segurança e privacidade

Detalhes de cada sistema: [android/07-seguranca-e-loja.md](../android/07-seguranca-e-loja.md) e [ios/07-seguranca-e-loja.md](../ios/07-seguranca-e-loja.md).

## Pressupostos

1. **O app está nas mãos do outro.** Qualquer pessoa abre o pacote, lê os textos e troca o código. Segredo no app não é segredo: chave de API com poder, regra de cobrança
   e "é administrador?" ficam no servidor.
2. **O servidor não confia no app**, nem no app íntegro. Confere tudo de novo.
3. **O isolamento do sistema é bom.** Um app não lê os arquivos do outro. O risco comum está no que o próprio app **expõe**: tela exportada, link profundo, log,
   área de transferência, backup, captura de tela, notificação na tela bloqueada.
4. **Aparelho perdido e aparelho emprestado** são mais comuns que invasor sofisticado.

## O roteiro: OWASP MAS

O padrão da área tem três partes: **MASVS** (o que exigir), **MASWE** (as fraquezas) e **MASTG** (como testar). Os oito grupos do MASVS viram esta lista:

| Grupo | A pergunta que importa |
|---|---|
| STORAGE | O token está no cofre? Algo sensível vai para log, backup ou cache? |
| CRYPTO | Uso a criptografia do sistema, com chave gerada no aparelho e algoritmo atual? |
| AUTH | A sessão expira, é revogável e é por aparelho? A biometria **libera uma chave** ou só devolve "sim"? |
| NETWORK | Tudo em TLS, sem exceção esquecida para teste? |
| PLATFORM | O que está exportado? O link profundo valida o que recebe? A WebView abre só o meu domínio? |
| CODE | Dependências em dia? Versão mínima do sistema ainda recebe correção? |
| RESILIENCE | Só se houver motivo: detectar adulteração. Não substitui o servidor |
| PRIVACY | Coleto só o necessário, digo a verdade na loja e deixo apagar? |

## Regras concretas

- **Token de sessão**: Keystore ou Keychain, só neste aparelho, fora do backup. Renovação com troca de token precisa tolerar **resposta perdida**, ou a pessoa é deslogada
  no elevador.
- **Biometria que protege de verdade** desbloqueia uma chave na área segura. Um `if (biometriaOk)` se contorna trocando o `if`.
- **Fixar certificado (*pinning*)**: não por padrão. Protege contra autoridade falsa e, em troca, derruba o app inteiro se o certificado mudar antes da atualização. Se usar,
  fixe a chave pública, com reserva e prazo.
- **Link profundo é entrada de estranho.** Trate como formulário público: valide, e nunca execute ação ("sair", "transferir") sem confirmação.
- **Log sem conteúdo**: nada de mensagem, token, e-mail ou localização. Vale também para o relatório de queda.
- **Tela bloqueada**: ofereça esconder o texto do aviso.
- **Dependência é código seu.** Uma biblioteca de análise lê tudo que o app lê, e a declaração na loja responde por ela.

## Privacidade exigida pelas lojas e pela lei

| Exigência | Onde |
|---|---|
| Declarar o que coleta, inclusive por bibliotecas | Play (Segurança dos dados) e App Store (rótulo de privacidade) |
| **Excluir a conta dentro do app** | App Store 5.1.1(v) [doc: I30]; a Play exige **também** um endereço na web que funcione sem o app [doc: A45] |
| Política de privacidade acessível no app | as duas |
| Bloquear, denunciar e moderar, se há conteúdo de usuários | App Store 1.2 [doc: I30]; Play tem regra equivalente |
| Consentimento e motivo para cada dado | LGPD |
| Proteção de crianças e adolescentes | **ECA Digital (Lei 15.211/2025)**, em vigor desde 17/03/2026 [doc: C9] |

Sobre o ECA Digital: vale para serviço dirigido a menores **ou de acesso provável por eles**. A ANPD começou por lojas e sistemas operacionais; o prazo de adaptação à
verificação de idade foi a março de 2027, com nova fase de fiscalização a partir de janeiro de 2027. [doc: C9] A página não trata de apps de conversa: antes de abrir um
app social ao público, confira a orientação final da ANPD e, se for o caso, um advogado.
