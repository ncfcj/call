# Testar, entregar e acompanhar

Teoria de teste: `testes-de-codigo`. Esteira: `fundamentos-devops`. Releases e tags: `fundamentos-github`. Aqui, o que muda no celular.

## A pirâmide do app

| Nível | Onde roda | O que pega | Quanto ter |
|---|---|---|---|
| Regra e estado | PC, em milissegundos | lógica, ordem de eventos, reconexão | quase tudo |
| Núcleo contra servidor de verdade | PC | protocolo, sessão, versões | cada fluxo |
| Tela isolada | PC (Robolectric; prévia do SwiftUI) | estados da tela, texto que não cabe | cada tela, nos estados que importam |
| Ponta a ponta | emulador, simulador ou aparelho | o app abre, entra, envia | poucos: 3 a 10 |
| **Aparelho real, à mão** | sua mão | áudio, Bluetooth, câmera, push, bateria, calor, fabricante | roteiro curto por release |

**O emulador não prova**: eco, latência de áudio, Bluetooth, consumo, calor, economia do fabricante, push com o aparelho dormindo, codec de hardware.

## Os casos que só existem no celular

Rode estes em toda função nova:

- [ ] Girar a tela e dividir a janela no meio da ação.
- [ ] Ir para o fundo e voltar; ir para o fundo, **o processo morrer**, e voltar.
- [ ] Modo avião no meio do envio; trocar de Wi-Fi para dados.
- [ ] Ligação chegando no meio.
- [ ] Permissão negada, e retirada nas configurações com o app aberto.
- [ ] Letra no maior tamanho, tema claro e escuro, leitor de tela.
- [ ] Pouco espaço em disco. Relógio errado.
- [ ] Atualizar **por cima** da versão anterior, com dados dentro. É onde moram as falhas de migração do banco.
- [ ] Dois aparelhos na mesma conta.

Matar o processo de propósito:

```sh
# Android: com o app já no fundo
adb shell am kill br.com.exemplo.app
# Android: forçar o sono do aparelho
adb shell dumpsys deviceidle force-idle      # desfazer: dumpsys deviceidle unforce
```

No iOS, pare pelo Xcode com o app no fundo. **Não** teste arrastando para fora: fechar à força muda as regras de segundo plano. [doc: I1]

## Em quais aparelhos

O mínimo útil: **um intermediário de 3 ou 4 anos**, um Samsung, um Xiaomi ou Motorola e a versão mínima do sistema. No iOS: o mais antigo que você promete e um atual. No
Brasil, em novembro de 2026, o Android tinha **88,5%** do uso e o iOS 11,5%. [terceiro: C8] Isso é a média do país: o que decide é o público do seu app.

Versão mínima do sistema: cada versão antiga a mais custa teste e desvio no código. Corte pela porcentagem de **seus** usuários e pelas APIs de que a função principal precisa.

## Entregar

1. **Assinatura é identidade.** Perdeu a chave do Android, não atualiza mais ninguém. Guarde cópia fora do PC e fora do repositório.
2. **O número interno só cresce** e nunca se repete, nem em build de teste.
3. **Build de release feito pela esteira**, a partir de um commit, nunca do PC de alguém.
4. **Solte aos poucos.** 5%, 20%, 50%, 100%, olhando quedas entre um passo e outro. Não há "voltar atrás" no celular: conserta-se com versão maior.
5. **Migração de banco só para a frente**, testada a partir das versões que ainda estão em uso.
6. Reserve tempo para a loja: a revisão pode recusar, e a recusa pede resposta, não discussão.

## Acompanhar

- **Taxa de sessões sem queda** e de travamento, por versão e por modelo. Um modelo ruim se esconde na média.
- Tempo de abertura p50 e p90. Motivo de cada morte do processo: Android tem `ApplicationExitInfo`, iOS tem MetricKit.
- As metas do **seu** app: ligação que tocou, segundos até ouvir, mensagens que falharam.
- Botão "enviar log" que mostra o que vai junto e não leva conteúdo.
- Sem coleta automática? Diga isso na loja e facilite o relato manual. Você enxerga menos, e isso é uma escolha.
