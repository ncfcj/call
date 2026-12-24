# Decisões e revisão

## Modelo de resposta

> **Recomendação:** uma frase.
> **Por quê:** o mecanismo, e a origem (medido, fonte ou suposição).
> **Custo e risco:** o que piora.
> **Como desfazer:** ou "não dá".
> **O que mudaria a resposta:** o número ou fato que inverteria a escolha.
> **Primeiro passo:** o menor, com a forma de saber se funcionou.

Reversível e barato: faça e observe. Difícil de desfazer (formato de dados, protocolo público, chave de assinatura): escreva um ADR.

## Escolhas comuns

| Pergunta | Comece com | Mude quando |
|---|---|---|
| Modelo de branch | Branch curta com PR | Precisa manter duas versões: branch de release |
| Deploy automático ou por botão? | Botão, com tudo automático depois dele | Testes confiáveis, volta automática e deploy que não derruba ninguém |
| Empurrar ou puxar? | Puxar, se o servidor não tem porta aberta | Nuvem com OIDC: empurrar é simples |
| Runner do GitHub ou próprio? | Do GitHub | Hardware, rede interna, ou custo **medido** |
| Action pronta ou script? | Script | A action faz algo difícil e bem mantido (cache, login na nuvem) |
| Composta ou reutilizável? | Composta | Quer padronizar jobs inteiros entre repositórios |
| SHA ou lockfile? | Lockfile, com o Dependabot ligado | Ferramenta sua não entende: SHA com comentário |
| Compose ou Kubernetes? | Compose | Várias máquinas e gente para cuidar |
| Homologação permanente? | Não: ambiente descartável | Integração externa que só existe lá |
| Monolito de workflow ou vários? | Um por **gatilho e propósito** | Arquivo que ninguém entende |
| Monitor próprio? | Externo gratuito, mais log local | Precisa correlacionar dados |

## Auditoria rápida de uma esteira

Pontue 0 (não), 1 (em parte) ou 2 (sim). Trate primeiro os zeros do alto da lista.

1. Consigo voltar a versão em minutos, e já fiz isso?
2. O backup foi restaurado de verdade nos últimos três meses?
3. Fico sabendo de uma queda antes do usuário?
4. PR de desconhecido não alcança segredo nem máquina minha?
5. A principal está verde, e quebra é tratada na hora?
6. O que vai ao ar é o que foi testado?
7. A CI dá o primeiro retorno em até 10 minutos?
8. Dependências e actions estão travadas **e** atualizadas?
9. Outra pessoa publicaria seguindo só o que está escrito?
10. A rodada agendada passa, e alguém olha quando falha?

## Plano de melhoria

Um gargalo por vez: medir, escolher a menor mudança, medir de novo. Ordem que costuma render:

1. **Voltar rápido.** Reduz o medo e o dano de tudo o que vem depois.
2. **Principal sempre verde.** Sem confiança na CI, nada mais funciona.
3. **CI rápida.**
4. **Lotes menores.**
5. **Deploy sem cerimônia.**
6. **Sinais do usuário e SLO.**
7. **Cadeia de fornecimento.** Suba para o topo se publica para terceiros.

## Diagnóstico de workflow

1. **Disparou?** Não: evento, filtro, branch padrão, política, workflow desligado, quem criou o evento.
2. **Começou?** Não: rótulos, runner desligado ou velho, limite de jobs, aprovação de ambiente ou de fork, `concurrency`.
3. **Falhou onde?** Preparação: imagem, action, permissão, rede. Seu comando: reproduza fora.
4. **Falha sempre?** Às vezes: teste instável, cache, corrida entre jobs, serviço externo.
5. **O que mudou** desde o último verde? Código, imagem `-latest`, action por tag, segredo vencido, política do GitHub.

## Perguntas antes de complicar

- Que incidente ou espera real isto evita? Quantas vezes por mês?
- Quem mantém daqui a um ano?
- O que acontece se eu **não** fizer?
- Dá para apagar algo em vez de acrescentar?
