# Bibliografia

Consultada em 24/12/2026. **Lido:** a página foi aberta nesta pesquisa. **Resumo:** só trecho, busca ou texto de terceiro. **Referência:** obra
conhecida, indicada sem releitura.

## Por onde começar

| Tempo | O quê |
|---|---|
| 1 hora | OWASP Top 10 (N1) e o CWE Top 25 (N2) |
| 1 tarde | As folhas da OWASP do assunto em que você está (G1 a G10) |
| 1 semana | *Real-World Cryptography* (L5), capítulos do que você usa |
| 1 mês | *Secure by Design* (L3) e *Building Secure and Reliable Systems* (L2), grátis |
| Sempre à mão | ASVS (N4) e *Security Engineering* (L1) |
| Praticar | PortSwigger Web Security Academy, https://portswigger.net/web-security (grátis, em laboratório próprio) |

## Normas e listas

| | Obra | |
|---|---|---|
| N1 | OWASP Top 10:2025. https://owasp.org/Top10/2025/0x00_2025-Introduction/ | lido |
| N2 | MITRE, CWE Top 25 de 2026. https://cwe.mitre.org/top25/archive/2026/2026_cwe_top25.html | lido |
| N3 | MITRE, CWE Top 25, análise. https://cwe.mitre.org/top25/archive/2026/2026_key_insights.html | lido |
| N4 | OWASP ASVS 5.0.0, 05/2025. https://github.com/OWASP/ASVS | resumo |
| N5 | OWASP API Security Top 10, 2023. https://owasp.org/projects/api-security-project | referência |
| N6 | NIST SP 800-63B-4, autenticadores e sessões. https://pages.nist.gov/800-63-4/sp800-63b/authenticators | lido |
| N7 | OWASP Top 10 para aplicações com modelos, 2026, na análise da CSA. https://cloudsecurityalliance.org/blog/2026/10/21/the-owasp-top-10-for-llm-applications-2026-what-changed-and-why-it-matters | resumo |
| N8 | RFC 8725, boas práticas de JWT. https://rfc-editor.org/rfc/rfc8725.html | lido |
| N9 | OWASP Web Security Testing Guide. https://owasp.org/www-project-web-security-testing-guide/ | referência |
| N10 | RFC 8826 e 8827, segurança do WebRTC. https://www.rfc-editor.org/rfc/rfc8826 | referência |
| N11 | RFC 9106, Argon2. https://www.rfc-editor.org/rfc/rfc9106 | referência |
| N12 | RFC 9420 (MLS) e RFC 9605 (SFrame). https://www.rfc-editor.org/rfc/rfc9420 | referência |
| N13 | NIST SP 800-61r3, resposta a incidentes, 04/2025. https://csrc.nist.gov/pubs/sp/800/61/r3/final | resumo |
| N15 | Microsoft, critérios de fronteira de segurança do Windows. https://www.microsoft.com/en-us/msrc/windows-security-servicing-criteria | lido |
| N16 | MITRE ATT&CK. https://attack.mitre.org/ | referência |
| N17 | ANSSI, guia de Rust seguro. https://anssi-fr.github.io/rust-guide/checklist.html | lido |
| N18 | FIRST, perguntas sobre o EPSS. https://www.first.org/epss/faq | lido |

## Guias práticos

Folhas da OWASP, em https://cheatsheetseries.owasp.org/cheatsheets/

| | Folha | |
|---|---|---|
| G1 | Password_Storage_Cheat_Sheet.html | lido |
| G2 | Session_Management_Cheat_Sheet.html | lido |
| G3 | Forgot_Password_Cheat_Sheet.html | lido |
| G4 | Authorization_Cheat_Sheet.html | resumo |
| G5 | WebSocket_Security_Cheat_Sheet.html | lido |
| G6 | File_Upload_Cheat_Sheet.html | lido |
| G7 | Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.html | lido |
| G8 | Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html | lido |
| G9 | Cross_Site_Scripting_Prevention_Cheat_Sheet.html | resumo |
| G10 | Content_Security_Policy_Cheat_Sheet.html | resumo |
| G11 | Shostack, as quatro perguntas. https://github.com/adamshostack/4QuestionFrame | resumo |
| G12 | Threat Modeling Manifesto. https://www.threatmodelingmanifesto.org/ | resumo |

## Estudos e medições

| | Obra | |
|---|---|---|
| E1 | Saltzer e Schroeder, *The Protection of Information in Computer Systems*, 1975. https://web.mit.edu/saltzer/www/publications/protection/ | resumo |
| E2 | Verizon DBIR 2026, no resumo da Descope. https://www.descope.com/blog/post/verizon-dbir-2026 | resumo |
| E3 | Microsoft, eficácia do segundo fator. https://www.microsoft.com/research/publication/how-effective-is-multifactor-authentication-at-deterring-cyberattacks/ | resumo |
| E4 | Google, Rust no Android, 11/2025. https://blog.google/security/rust-in-android-move-fast-fix-things/ | lido |
| E5 | Anthropic, como contém o Claude. https://www.anthropic.com/research/how-we-contain-claude | lido |
| E6 | Cloudflare, DDoS no 3º trimestre de 2026. https://blog.cloudflare.com/ddos-threat-report-2026-q3/ | lido |
| E8 | Cloudflare, pós-quântico, 12/2026. https://blog.cloudflare.com/pq-your-domain/ | lido |
| E9 | Discord, chamadas de ponta a ponta, 05/2026. https://discord.com/blog/every-voice-and-video-call-on-discord-is-now-end-to-end-encrypted | lido |

## Incidentes

| | Caso | |
|---|---|---|
| I1 | crates.io, 08/2026. https://www.stepsecurity.io/blog/arrayref-rust-crate-supply-chain-attack | lido |
| I2 | npm, linha do tempo da Unit 42. https://unit42.paloaltonetworks.com/monitoring-npm-supply-chain-attacks/ | lido |
| I3 | axios, 03/2026. https://www.bleepingcomputer.com/news/security/axios-npm-hack-used-fake-teams-error-fix-to-hijack-maintainer-account/ | lido |
| I4 | xz, CVE-2024-3094. https://openwall.com/lists/oss-security/2024/03/29/4 | referência |
| I5 | Notepad++. https://www.helpnetsecurity.com/2026/02/02/2025-notepad-supply-chain-compromise/ | lido |
| I6 | AnyDesk. https://anydesk.com/en/public-statement-2-2-2024 | resumo |
| I7 | Discord e fornecedor. https://discord.com/press-releases/update-on-security-incident-involving-third-party-customer-service | resumo |
| I8 | Equifax, relatório da Câmara dos EUA. https://www.securityweek.com/us-house-report-blasts-equifax-over-poor-security-leading-massive-2017-breach/ | resumo |
| I9 | Capital One. https://krebsonsecurity.com/2019/08/what-we-can-learn-from-the-capital-one-hack/ | resumo |
| I10 | WebRTC, corrida do `ClientHello`. https://www.enablesecurity.com/blog/novel-dos-vulnerability-affecting-webrtc-media-servers/ | lido |
| I11 | Discord desktop. https://portswigger.net/daily-swig/discord-desktop-app-vulnerable-to-rce-via-chained-exploit | resumo |
| I12 | HTTP/2: MadeYouReset (https://kb.cert.org/vuls/id/767506) e o `hyper` (https://seanmonstar.com/blog/hyper-http2-didnt-madeyoureset/) | resumo |
| I13 | Issue que comanda agente. https://flatt.tech/research/posts/poisoning-claude-code-one-github-issue-to-break-the-supply-chain/ | lido |

## Rust

| | Aviso | |
|---|---|---|
| R1 | RUSTSEC-2024-0363, `sqlx`. https://rustsec.org/advisories/RUSTSEC-2024-0363.html | lido |
| R2 | RUSTSEC-2023-0065, `tungstenite`. https://rustsec.org/advisories/RUSTSEC-2023-0065.html | lido |
| R3 | CVE-2024-24576. https://nvd.nist.gov/vuln/detail/CVE-2024-24576 | resumo |
| R4 | CVE-2026-33056, Cargo e `tar`. https://blog.rust-lang.org/2026/03/21/cve-2026-33056 | resumo |
| R5 | CVE-2026-5222, Cargo e registros alternativos. https://blog.rust-lang.org/2026/05/25/cve-2026-5222/ | lido |
| R6 | Espera de versão no Cargo: https://doc.rust-lang.org/cargo/reference/config.html (`registry.global-min-publish-age`) e https://socket.dev/blog/rust-cargo-cooldowns | lido |

Ferramentas da comunidade: https://github.com/rust-secure-code/projects

## Lei

| | Texto | |
|---|---|---|
| B1 | Resolução CD/ANPD 15/2024, no resumo do Mattos Filho. https://www.mattosfilho.com.br/unico/regulamento-incidente-seguranca/ | resumo |
| B2 | LGPD. https://www.planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709.htm | referência |
| B3 | Marco Civil. https://www.planalto.gov.br/ccivil_03/_ato2011-2014/2014/lei/l12965.htm | resumo |
| B4 | Lei 12.737/2012, https://planalto.gov.br/ccivil_03/_ato2011-2014/2012/lei/l12737.htm, com as penas mudadas pela Lei 14.155/2021, https://planalto.gov.br/ccivil_03/_ato2019-2022/2021/lei/l14155.htm | resumo |

## Livros

Nenhum foi relido nesta pesquisa: são a base e a indicação de estudo.

| | Livro | Por quê |
|---|---|---|
| L1 | Ross Anderson, *Security Engineering*, 3ª ed., 2020. https://www.cl.cam.ac.uk/archive/rja14/book.html | O panorama: técnica, pessoas e incentivos |
| L2 | Adkins e outros, *Building Secure and Reliable Systems*, 2020. https://google.github.io/building-secure-and-reliable-systems | Segurança e confiabilidade juntas; grátis |
| L3 | Johnsson, Deogun e Sawano, *Secure by Design*, 2019. https://www.manning.com/books/secure-by-design | Tipos que não aceitam valor inválido |
| L4 | Adam Shostack, *Threat Modeling*, 2014 | STRIDE e método |
| L5 | David Wong, *Real-World Cryptography*, 2021. https://www.manning.com/books/real-world-cryptography | Qual ferramenta para qual problema |
| L6 | Jean-Philippe Aumasson, *Serious Cryptography*, 2ª ed., 2024. https://nostarch.com/SeriousCrypto | Por dentro dos algoritmos, com Rust |
| L7 | Michal Zalewski, *The Tangled Web*, 2011 | Por que o navegador é assim |
| L8 | Tanya Janca, *Alice and Bob Learn Secure Coding*, 2025 | Prática por linguagem, inclui Rust |

## O que não foi verificado

- Os livros e os textos de lei não foram relidos por inteiro.
- As receitas de Windows (DLL, *pipe*, CFG) vêm da documentação e da prática; não foram executadas aqui.
- Números de relatório de fornecedor (E2, E6, E8) medem os clientes deles, não a internet toda.
- Os trechos marcados **[testado]** rodaram no Linux, isolados, não dentro do Call.
