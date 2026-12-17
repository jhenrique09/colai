# Fase 0 — Spikes (vai/não vai)

Binários descartáveis em `spikes/` (workspace Cargo próprio, fora do workspace principal).
Eles só existem para responder às perguntas da seção 7 do `PLAN.md` antes de escrever o
código de verdade. Nenhum deles loga conteúdo do clipboard, só tamanhos e tipos.

```sh
cd spikes
cargo build
```

**Permissão de Acessibilidade.** Nos spikes, a permissão vai para o **terminal** que roda o
binário (Terminal, iTerm, Ghostty…), não para o spike. Conceda em *Ajustes do Sistema >
Privacidade e Segurança > Acessibilidade* e reabra o terminal.

**Secure input.** Se o terminal estiver com *Secure Keyboard Entry* ligado (ou um campo de
senha estiver em foco em qualquer app), o macOS liga o secure input globalmente e o
`spike-hotkey` se recusa a interceptar. Desligue antes de testar.

## 1. `spike-hotkey` — ⌘V com escopo + re-post

```sh
./target/debug/spike-hotkey                       # só observa e re-posta, sem converter
./target/debug/spike-hotkey --transform           # troca o texto do clipboard por CAIXA ALTA antes de colar
./target/debug/spike-hotkey --targets com.microsoft.teams2,com.apple.TextEdit --rereg-delay-ms 30
```

O que ele faz:
- observa `NSWorkspaceDidActivateApplicationNotification`;
- registra ⌘V com `RegisterEventHotKey` **só** quando o bundle id do app em foco está em `--targets`
  (padrão: `com.microsoft.teams2`, `net.whatsapp.WhatsApp`, `com.google.Chrome`) e desregistra nos outros apps;
- ao receber ⌘V: (opcional) converte, desregistra, posta ⌘V com `CGEventPost` e registra de novo
  depois de `--rereg-delay-ms` (padrão 30 ms);
- o keycode do "v" vem do layout atual via `UCKeyTranslate` (teste também com Dvorak/ABNT2);
- loga a latência do ⌘V até o re-post (com média e máximo) e avisa se a hotkey disparar
  durante um ciclo em andamento (`REENTRANTE`).

O que observar:
- [ ] Em cada app alvo, ⌘V cola **uma vez** (sem duplicar, sem sumir).
- [ ] Com `--transform`, o texto colado sai em caixa alta, ou seja, a troca do clipboard acontece antes da leitura.
- [ ] A hotkey tem precedência sobre o ⌘V do menu do app (o log mostra "⌘V interceptado").
- [ ] Em apps fora da lista, ⌘V continua normal e o log não mostra interceptação.
- [ ] Nenhuma mensagem `REENTRANTE`. Se aparecer, aumentar `--rereg-delay-ms` e anotar o menor valor estável.
- [ ] Latência típica < 20 ms e máxima < 50 ms.
- [ ] Segurar ⌘ e apertar V várias vezes seguidas não trava nem cola em loop.

Limitação conhecida do spike: ele só reavalia o registro quando o app em foco muda.
Se o secure input ligar ou desligar sem troca de app, troque de app e volte.

## 2. `spike-pasteboard` — data provider e restauração

```sh
./target/debug/spike-pasteboard --html ../docs/fidelity-samples/todas.html --text ../docs/fidelity-samples/todas.txt
./target/debug/spike-pasteboard --html x.html --no-restore      # para a matriz de fidelidade
./target/debug/spike-pasteboard --html x.html --debounce-ms 150 --cap-ms 2000 --exit-after 60
```

O que ele faz:
- grava um `NSPasteboardItem` com *data provider* para `public.html` (com `<meta charset="utf-8">`
  no início) e/ou `public.utf8-plain-text`, mais `org.nspasteboard.TransientType` (vazio);
- loga **cada** callback do provider: tipo pedido, número da leitura, tempo desde a gravação e `changeCount`;
- quando as leituras param por `--debounce-ms` (ou ao atingir `--cap-ms`), restaura o texto que
  estava antes, **só se** o `changeCount` ainda for o nosso.

Diferença em relação ao app final: aqui o teto conta a partir da **1ª leitura**, e não da gravação,
para dar tempo de trocar de app e colar à mão.

**Atenção:** o spike substitui o conteúdo do seu clipboard. Se ele sair antes de alguém ler,
os dados prometidos se perdem e o clipboard fica vazio.

O que observar (anotar por app: Teams, WhatsApp, Chrome, Outlook):
- [ ] Quantas vezes o app lê cada tipo ao colar, e em quantos ms depois da 1ª leitura chega a última.
- [ ] Se o app lê algum tipo **antes** do ⌘V (ao ganhar foco, por exemplo), o que dispararia a restauração cedo.
- [ ] Se um gerenciador de clipboard (Raycast, Paste, Maccy…) lê os dados mesmo com `TransientType`.
- [ ] Depois da restauração, ⌘V de novo cola o texto original.
- [ ] Copiar outra coisa durante o ciclo gera "NÃO restaurado: changeCount mudou".

## 3. `spike-inspect` — bundle ids e títulos reais

```sh
./target/debug/spike-inspect               # Ctrl+C para sair
./target/debug/spike-inspect --exit-after 30
```

A cada segundo imprime o bundle id, o nome e o pid do app em foco e o título da janela em
foco (via AX). Quando o clipboard muda, lista os tipos dele (útil para ver se Teams/Chrome
põem HTML ou RTF ao copiar e para identificar marcadores de conteúdo sensível).

## Critérios de vai/não vai

| # | Pergunta (`PLAN.md` §7) | Vai se… | Se não… |
|---|---|---|---|
| 1 | A hotkey Carbon de ⌘V tem precedência sobre o atalho do menu do app? | Interceptou em todos os apps alvo | Fallback: CGEventTap ativo que reescreve o clipboard e deixa o evento seguir |
| 2 | O re-post via `CGEventPost` cola uma vez, sem loop? | Sem duplicar e sem `REENTRANTE` com atraso ≤ 50 ms | Investigar `kCGEventSourceUserData` para marcar o evento próprio |
| 3 | O data provider avisa quando o app leu? | Leituras acontecem só no ⌘V e terminam em < 2 s | Restaurar só por tempo (sem debounce) ou desligar restauração por padrão |
| 4 | O Teams lê o clipboard mais de uma vez? | O debounce de 150 ms cobre todas as leituras | Ajustar debounce/teto |
| 5 | Gerenciadores de clipboard respeitam `TransientType`? | Não leem durante o ciclo | Já mitigado por `changeCount` + teto; documentar |
| 6 | O WhatsApp Desktop aceita HTML? Como neutralizar `*`/`_` literais? | Ver `fidelity-matrix.md` | Perfil WhatsApp só em texto |
| 7 | Bundle ids/títulos dos presets | Confirmados com `spike-inspect` | Ajustar os presets |

## Veredito (17/12/2026): **VAI**

| # | Resposta |
|---|---|
| 1 | ✅ A hotkey Carbon intercepta ⌘V no Teams, WhatsApp e Chrome |
| 2 | ✅ Re-post cola 1×, sem loop, inclusive em rajada; latência máx 11,8 ms; re-registro de 30 ms basta |
| 3 | ✅ O data provider só é lido no ⌘V; ciclo termina ~2 ms após a 1ª leitura |
| 4 | ✅ Teams lê cada tipo 1× (texto e HTML); debounce de 150 ms cobre |
| 5 | — Não testado (sem gerenciador de clipboard instalado); mitigado por `changeCount` + teto |
| 6 | ✅ WhatsApp Desktop ignora o HTML e usa o texto; literais neutralizados com sósias |
| 7 | ✅ Teams, WhatsApp e Chrome confirmados; Outlook, Teams Web e WhatsApp Web pendentes |

## Resultados

Preencher depois de rodar. Anotar versão do macOS, versão de cada app e layout de teclado.

| Data | macOS | App (versão) | Spike | Resultado | Observações |
|---|---|---|---|---|---|
| 17/12/2026 | 27.2.1 (arm64) | Teams (`com.microsoft.teams2`) | hotkey `--transform` | ✅ colou 1× em caixa alta | latência 10,3 ms (transform 5,9 ms); sem `REENTRANTE` |
| 17/12/2026 | 27.2.1 (arm64) | WhatsApp Desktop | hotkey `--transform` | ✅ colou 1× em caixa alta | latência 2,5 ms (transform 1,9 ms); sem `REENTRANTE` |
| 17/12/2026 | 27.2.1 (arm64) | Zed (fora da lista) | hotkey | ✅ hotkey desregistrada ao focar | ⌘V normal |
| 17/12/2026 | 27.2.1 (arm64) | Chrome | hotkey `--transform` | ✅ 13 ⌘V (9 em rajada, ~150 ms entre eles) | latência máx 11,8 ms, típica 0,5–2,5 ms; sem `REENTRANTE` |
| 17/12/2026 | 27.2.1 (arm64) | Teams | hotkey `--transform`, rajada | ✅ 7 ⌘V seguidos (~150 ms entre eles) | latência 1–3,5 ms; sem `REENTRANTE`; o re-registro de 30 ms nunca atrapalhou |
| 17/12/2026 | 27.2.1 (arm64) | Teams | pasteboard (`todas`) | ✅ leu só no ⌘V | ordem: `public.utf8-plain-text` #1 e `public.html` #1, 2 ms entre elas; 1 leitura de cada; `pasteboardFinishedWithDataProvider` veio **entre** as duas leituras (não usar como sinal de fim); debounce de 150 ms fechou o ciclo; restauração ok (changeCount 761→762) |
| 17/12/2026 | 27.2.1 (arm64) | Teams | pasteboard (`todas`) | ✅ usou o HTML | ver `fidelity-matrix.md` |
| 17/12/2026 | 27.2.1 (arm64) | layout atual do usuário | hotkey | ✅ `'v'` = keycode 9 | Dvorak não testado |

### Bundle ids e títulos confirmados

| App | Bundle id | Exemplo de título da janela |
|---|---|---|
| Teams (novo) | `com.microsoft.teams2` ✅ | `Chat \| <participantes> \| <organização> \| <e-mail da conta>` |
| WhatsApp Desktop | `net.whatsapp.WhatsApp` ✅ | `\u{200E}WhatsApp` (nome e título começam com U+200E, marca LTR) |
| Outlook | | |
| Chrome | `com.google.Chrome` ✅ | `<título da aba> - Google Chrome` |
| Chrome (aba WhatsApp Web) | | |
| Chrome (aba Teams Web) | | |
| Safari | | |
| Edge | | |

**Achados do `spike-pasteboard` (17/12/2026):**
- O spike só guarda o **texto** anterior para restaurar. No teste, o usuário tirou um print para o
  clipboard logo depois, e o 2º ⌘V colou a imagem (esperado, porque o print foi uma cópia nova). O app final
  precisa guardar **todos os tipos de todos os itens** do snapshot (texto, RTF, HTML, imagem,
  arquivos), não só o texto, mesmo que só converta clipboards de texto.

**Achados do `spike-inspect` (17/12/2026):**
- O WhatsApp Desktop põe um U+200E invisível antes do nome e do título. O matching por título
  precisa normalizar (remover marcas bidi U+200E/U+200F/U+202A–U+202E e U+2066–U+2069) antes do
  `contains`/regex, senão uma regra `title_contains = "WhatsApp"` com `^WhatsApp` em regex falha.
- O título do Teams traz nomes de participantes e o e-mail da conta. Títulos de janela são dado
  pessoal: o diagnóstico e os logs **não** devem gravar o título completo (só se casou ou não com
  a regra, e qual regra).
