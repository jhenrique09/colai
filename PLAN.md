# Colaí — plano de implementação

> *Cola aí, do jeito certo.* / *Paste it right.*
>
> App de barra de menus (macOS) que intercepta o Cmd+V em apps configurados
> e converte markdown do clipboard para o formato que aquele app entende (HTML rico para Teams/Outlook,
> sintaxe própria para WhatsApp etc.), com notificação a cada conversão.

## 1. Decisões tomadas

| Tema | Decisão |
|---|---|
| Plataformas | **Somente macOS por enquanto.** Windows e Linux ficam para depois; a camada `Platform` fica isolada para permitir outros backends (Windows primeiro, X11 depois). As notas de pesquisa do Windows estão no Apêndice A. |
| Linguagem | Rust (workspace com vários crates). |
| UI de configuração | Tauri v2 + Svelte. A janela só existe enquanto está aberta e é destruída ao fechar. |
| Acionamento | Interceptar Cmd+V (opção C), **com escopo**: só enquanto um app monitorado está em foco. |
| Regras | Por processo (bundle id) **e** por título de janela (Teams/WhatsApp no navegador) já na v1. |
| Idiomas | pt-BR e en desde o primeiro commit (Fluent, um único catálogo compartilhado entre Rust e Svelte). |
| Distribuição | Uso pessoal: assinatura local estável no macOS. A pipeline já fica preparada para assinatura real (Developer ID + notarização). |
| Rede | Nenhuma. Sem telemetria, sem update automático na v1. O conteúdo do clipboard nunca sai da máquina nem vai para o log. |
| Nome | **Colaí**, sempre com acento para o usuário (assim não é lido como "AI"). Identificadores técnicos sem acento: `colai`. |

### Identidade

| Onde | Forma |
|---|---|
| Nome exibido (`CFBundleDisplayName`, barra de menus, notificações, janela) | **Colaí** |
| Bundle id / identifier do Tauri | `dev.colai.app` |
| Executável, crates, pasta de config, logs | `colai`, `colai-core`, `Colai/` |
| Certificado local de assinatura | `Colai Dev` |
| Slogan | pt: "Cola aí, do jeito certo." / en: "Paste it right." |
| Ícone (rascunho) | um `*` de markdown virando uma gota de cola |

## 2. Arquitetura

```
colai/
├─ Cargo.toml                    # workspace
├─ crates/
│  ├─ colai-core/              # puro, sem I/O: parse, detecção, renderizadores
│  ├─ colai-platform/          # trait Platform + impl macos/ (outros backends no futuro)
│  └─ colai-engine/            # regras, pipeline de paste, restauração, config
├─ app/
│  ├─ src-tauri/                 # barra de menus, notificações, comandos IPC, i18n no Rust
│  └─ src/                       # Svelte: telas de configuração
├─ locales/
│  ├─ pt-BR/*.ftl
│  └─ en/*.ftl
└─ docs/ (matriz de testes, notas dos spikes)
```

### 2.1 `colai-core`
- **Parser:** `pulldown-cmark` com GFM (tabelas, riscado, task lists).
- **Detecção:** `detect(text) -> Score`. Pontua eventos estruturais (títulos, listas com 2 ou mais itens, ênfase, blocos de código, tabelas, links, citações), pondera pelo tamanho do texto e compara com um limiar (sensibilidade baixa/média/alta).
- **Renderizadores** (`trait Renderer { fn render(&Ast, &Options) -> Output }`):
  - `html`: HTML "seguro para chat", com opções:
    - `headings: native | bold`
    - `tables: html | monospace`
    - `nested_lists: native | flatten`
    - `code: pre | inline-styled`
    - task list → ☐/☑
  - `whatsapp`:
    - `*negrito*`, `_itálico_`, `~riscado~`, `` `inline` ``, ```` ``` ```` em bloco, `> `, `- `, `1. `
    - título → `*TÍTULO*` (caixa alta opcional)
    - link → `texto (url)`, ou só a url quando o texto é igual a ela
    - imagem → `[imagem: alt] url`
    - tabela → bloco monoespaçado alinhado com `unicode-width`, ou lista `campo: valor`
    - ênfase no meio de palavra é removida, porque o WhatsApp não renderiza
    - `*` `_` `~` `` ` `` literais que poderiam formar par viram sósias (`∗` `ˍ` `∼` `ˋ`). Caracteres invisíveis (U+200B) **não** funcionam: o WhatsApp formata mesmo assim (validado no spike)
  - `plain`: tira o markdown e preserva a estrutura (marcadores de lista, quebras de linha).
  - `passthrough`: não mexe no texto.
- `Output { plain: String, html: Option<String> }`. O HTML sempre vai acompanhado de uma alternativa em texto puro.

### 2.2 `colai-platform`
```rust
trait Platform {
    fn foreground(&self) -> ForegroundInfo;              // processo, bundle id, pid, título
    fn watch_foreground(&self, tx: Sender<FgEvent>);    // troca de app + troca de título
    fn set_paste_intercept(&self, on: bool);            // registra/desregistra Cmd+V
    fn clipboard_snapshot(&self) -> ClipSnapshot;       // TODOS os tipos de todos os itens (para restaurar), texto, flags de sensível
    fn clipboard_write_lazy(&self, out: Output, on_read: Callback); // fornecimento sob demanda
    fn clipboard_restore(&self, snap: ClipSnapshot, guard: SeqNo);
    fn post_paste(&self);                               // Cmd+V sintético
    fn post_undo(&self);
    fn running_apps(&self) -> Vec<AppInfo>;             // para o seletor na UI (com ícone)
    fn permissions(&self) -> PermissionState;
}
```

> **Implementado (Fase 2):** `crates/colai-platform`. Diferenças em relação ao esboço acima: as leituras do clipboard, as hotkeys e as trocas de foco/título chegam como `PlatformEvent` num único handler (na main thread), em vez de `Sender`/callback por chamada; há `clipboard_peek` (barato) separado de `clipboard_snapshot` (todos os tipos de todos os itens); atalhos genéricos via `register_hotkey(id, Accelerator)`; `schedule(delay, task)` para os timers do engine. Teste manual: `cargo run -p colai-platform --example smoke`.

O trait continua genérico (sem tipos do AppKit na assinatura) para que um backend Windows possa ser adicionado depois sem mexer no engine.

**macOS** (`objc2`, `objc2-app-kit`, FFI para Carbon, AX e CoreGraphics):
- Foco: `NSWorkspace.didActivateApplicationNotification` (sem permissão).
- Título: `AXObserver` com `kAXFocusedWindowChangedNotification` + `kAXTitleChangedNotification` no app em foco (Acessibilidade). Antes de casar regras, remover marcas bidi (U+200E/U+200F, U+202A–U+202E, U+2066–U+2069): o WhatsApp Desktop prefixa nome e título com U+200E.
- Interceptação: `RegisterEventHotKey` para ⌘V **só enquanto o app em foco casa com uma regra** (hotkey Carbon não exige permissão). Antes, avaliar o crate `global-hotkey` (o mesmo do Tauri), que já registra e desregistra dinamicamente.
- Re-post: `CGEventPost` de ⌘V (precisa de Acessibilidade).
- Clipboard: `NSPasteboardItem` com *data provider* (o app só recebe os dados quando lê, e isso gera o callback que dispara a restauração). Grava junto `org.nspasteboard.TransientType` para gerenciadores de clipboard ignorarem a versão intermediária.
- Layout de teclado: mapear o caractere "v" para keycode via `UCKeyTranslate` e remapear quando o layout mudar (Dvorak etc.).
- Toda a parte Cocoa/Carbon roda na main thread (via `run_on_main_thread` do Tauri).

### 2.3 `colai-engine`
Pipeline ao receber o Cmd+V interceptado:

```
1. snapshot do clipboard
2. pass-through (cola o original sem mexer) se:
   - pausado | conteúdo sensível | já tem HTML/RTF | score abaixo do limiar
   - secure input ativo | sem permissão de Acessibilidade
3. converter com o perfil da regra (orçamento: < 5 ms para 100 KB)
4. gravar o Output sob demanda e marcado como transitório
5. desregistrar a hotkey → post_paste → registrar de novo
6. restauração: debounce de 150 ms após a última leitura do app, teto de 2 s;
   só restaura se o changeCount ainda for o nosso (não sobrescreve uma cópia nova do usuário)
7. notificação + guardar "última conversão" (para desfazer)
```

**Invariante de segurança: o Cmd+V do usuário nunca pode quebrar.** Qualquer erro, ou mais de 300 ms no passo 2–4, aborta e cola o original. O app nunca registra a interceptação se não conseguir re-postar a tecla (sem permissão de Acessibilidade ou com secure input ativo).

### 2.4 Configuração
TOML em `~/Library/Application Support/Colai/config.toml`, versionado (`schema = 1`, com migrações) e recarregado ao vivo (`notify`).

```toml
schema = 1
language = "auto"          # auto | pt-BR | en
sensitivity = "medium"
notify = "every"           # every | first-per-app | never
launch_at_login = true

[shortcuts]
paste_raw = "CmdOrCtrl+Alt+Shift+V"   # cola sem converter
undo_last = "CmdOrCtrl+Alt+Z"         # desfaz no app e cola o original
toggle_pause = "CmdOrCtrl+Alt+P"

[[rules]]
name = "Teams"
enabled = true
match = { mac_bundle = "com.microsoft.teams2" }
profile = "teams"

[[rules]]
name = "WhatsApp Web"
match = { process = ["Google Chrome", "Microsoft Edge", "Safari"], title_contains = "WhatsApp" }
profile = "whatsapp"

[profiles.teams]
format = "html"
options = { headings = "bold", tables = "html" }
restore_clipboard = true
```

Os atalhos usam a sintaxe de acelerador do Tauri (`CmdOrCtrl`), que no macOS vira ⌘ e já deixa a config portável. A chave `mac_bundle` tem prefixo de plataforma para que um futuro `win_exe` entre sem migração.

Presets que já vêm prontos (os bundle ids são confirmados no spike): Teams, Teams Web, WhatsApp, WhatsApp Web, Outlook, Slack.

## 3. Interface

**Barra de menus:**
- status (Ativo/Pausado)
- Pausar 15 min / 1 h / até reativar
- Desfazer última conversão
- Configurações…
- Sair

O ícone muda conforme o estado. Roda como `ActivationPolicy::Accessory` (sem ícone no Dock).

**Janela de configurações (Svelte):**
1. **Apps monitorados.** Lista de regras com toggle, perfil e botão de editar. Há duas formas de adicionar:
   - **Escolher entre apps em execução**, numa lista com ícones.
   - **Capturar app em foco**: contagem de 3 s, você clica no app (ou na aba do navegador) e a regra é preenchida com processo e título.
   - Também dá para editar manualmente: processo, título (contém/regex) e perfil.
2. **Formatos/perfis.** Opções de cada renderizador, com **preview ao vivo**: cola um markdown e vê a saída de cada perfil, com botão "copiar resultado".
3. **Geral.** Idioma, iniciar com o sistema, notificações, sensibilidade da detecção, atalhos.
4. **Permissões.** Status da Acessibilidade, botão que abre o painel certo dos Ajustes e verificação automática até a permissão ser concedida.
5. **Diagnóstico.** Linha do tempo das últimas interceptações (app, regra, decisão, motivo, tempos, tamanho). **Nunca mostra o conteúdo nem o título da janela** (o título do Teams traz nomes de participantes e o e-mail da conta). Botão para abrir a pasta de logs.

**Onboarding** na primeira execução: idioma → permissão → escolher presets → teste guiado.

## 4. i18n
- Fonte única: `locales/{pt-BR,en}/*.ftl` (Fluent).
- Rust: `fluent-templates` (barra de menus, notificações, erros). Svelte: `@fluent/bundle`, importando os mesmos `.ftl` via Vite.
- Idioma detectado por `sys-locale`, com fallback para `en`. A troca de idioma vale na hora (o menu da barra de menus é reconstruído).
- Teste no CI garante que as chaves de pt-BR e en são as mesmas. Strings soltas no código são proibidas (verificado por lint/grep no CI).

## 5. Como cada limitação é tratada

| # | Limitação | Solução |
|---|---|---|
| 1 | Windows e Linux | Fora do escopo por enquanto. O trait `Platform` isola o código e permite novos backends (Windows primeiro, depois X11). Pesquisa do Windows preservada no Apêndice A. |
| 2 | Teams/WhatsApp no navegador | Regra por processo + título (contém/regex). O título vem via AX (mesma permissão já exigida). PWAs são cobertos pelo título. Botão "capturar app em foco". |
| 3 | Falsos positivos | Score estrutural via parser (não regex) com sensibilidade configurável. Ignora o que já tem HTML/RTF. Atalho para colar sem converter, atalho para desfazer (Cmd+Z no app + cola o original), pausa pela barra de menus, e regra pode ser "sempre converter". Corpus rotulado de exemplos para medir a precisão. |
| 4 | Senhas/conteúdo sensível | Pass-through se o clipboard tiver `org.nspasteboard.ConcealedType`/`TransientType`/`AutoGeneratedType`. A escrita intermediária vai marcada como transitória. Logs nunca têm conteúdo. Nenhuma permissão de rede no Tauri. |
| 5 | Assinatura | Certificado de assinatura autoassinado no Keychain ("Colai Dev") + bundle id fixo. A permissão do TCC fica presa ao *designated requirement* e sobrevive aos rebuilds. Testes de permissão sempre no `.app` empacotado (`tauri build --debug`), porque no `tauri dev` a permissão iria para o terminal. O CI já tem as etapas de assinatura Developer ID e notarização (vazias por enquanto). |
| 6 | Fidelidade no Teams | Spike de matriz de fidelidade (Teams desktop/web, Outlook, WhatsApp desktop/web × cada construção markdown). O renderizador HTML tem opções por construção, e os presets usam o que sobreviveu no teste. Golden tests (`insta`) congelam a saída. |
| 7 | Corrida ao restaurar o clipboard | Fornecimento sob demanda (data provider do `NSPasteboardItem`) indica **quando** o app leu. Restaura depois do debounce, só se o `changeCount` ainda for o nosso, com teto de 2 s. Dá para desligar por regra. |
| + | Monitoramento de teclado / EDR | Sem CGEventTap: hotkey registrada só com app monitorado em foco. Assim o app não observa o teclado inteiro. |
| + | Hook desligado por timeout | Não se aplica a hotkeys. O pipeline tem watchdog de 300 ms com fallback para colar o original. |
| + | Secure input | Detecta e não intercepta nesse caso, o que evita quebrar o paste. |

## 6. Fases

**Fase 0 — Spikes (vai/não vai).** ✅ Binários descartáveis em `spikes/`:
1. ⌘V via `RegisterEventHotKey` com escopo + `CGEventPost` no Teams, WhatsApp e Chrome. Medir latência. *Fallback, se falhar:* CGEventTap ativo, que reescreve o clipboard e deixa o evento seguir.
2. Timing do data provider do `NSPasteboardItem` na leitura pelo Teams, WhatsApp e Chrome.
3. Matriz de fidelidade: colar o HTML e o texto WhatsApp de teste em cada app e registrar em `docs/fidelity-matrix.md`.
4. Confirmar bundle ids e títulos reais (Teams, WhatsApp, Outlook).

**Fase 1 — `colai-core`.** ✅ Parser, detecção, os 4 renderizadores, golden tests, `proptest` (nenhum input causa panic), corpus de detecção e benchmark.

**Fase 2 — Plataforma macOS.** ✅ Foco/título, interceptação com escopo, clipboard sob demanda, permissões, apps em execução.

**Fase 3 — Engine + config.** ✅ *Implementado em `crates/colai-engine` (27 testes com `FakePlatform`). Hot reload por polling de mtime a cada 2 s (sem `notify`: funciona com editores que substituem o arquivo). Teste manual: `cargo run -p colai-engine --example headless`.* Matching de regras, pipeline com invariantes e watchdog, restauração, desfazer, pausa, config TOML com hot reload e migrações, presets.

**Fase 4 — App Tauri.**
- Barra de menus e notificações (`tauri-plugin-notification`)
- autostart, single-instance (`tauri-plugin-autostart`, `tauri-plugin-single-instance`)
- telas Svelte, onboarding e i18n completo
- capabilities mínimas e CSP estrita

**Fase 5 — Endurecimento e empacotamento.**
- Logs com rotação (`tracing`, sem conteúdo) e tela de diagnóstico
- Assinatura autoassinada; `.dmg`/`.app`
- Checklist de teste manual (`docs/test-matrix.md`) e CI (GitHub Actions: build + testes em runner macOS)

**Futuro (fora da v1):** backend Windows (ver Apêndice A), ações dentro da notificação ("desfazer"), perfis extras (Slack mrkdwn, Telegram, Discord passthrough), Linux X11, assinatura pública + auto-update.

## 7. Riscos em aberto (o spike responde)

> **Respondidos na Fase 0 (17/12/2026): veredito VAI.** Detalhes em `docs/spikes.md` e `docs/fidelity-matrix.md`. Resumo: a hotkey Carbon tem precedência sobre o ⌘V do menu; o re-post cola 1× sem loop; o Teams lê cada tipo 1×; o WhatsApp Desktop ignora HTML (perfil só texto); o `<h1>` no Teams sai sem negrito (preset usa títulos em negrito ou h1→h2). Pendentes: Outlook, Teams Web, WhatsApp Web e gerenciadores de clipboard.

- Se hotkey Carbon para ⌘V tem precedência sobre o atalho do menu do app em todas as versões atuais do macOS (a expectativa é que sim).
- Se o WhatsApp Desktop descarta HTML colado e como neutralizar `*`/`_` literais sem quebrar a formatação.
- Se o Teams lê o clipboard mais de uma vez (o debounce cobre).
- Gerenciadores de clipboard que lêem os dados mesmo com TransientType, disparando a restauração cedo (por isso a mitigação inclui o `changeCount` e o teto).

## 8. Decisões pendentes (não bloqueiam o início)
- Padrão de notificação: a cada conversão (pedido original) ou só a primeira por app por sessão.

## Apêndice A — Notas para um futuro backend Windows

Fora do escopo atual. Ficam registradas aqui para quando o Windows voltar ao plano.

**Backend** (crate `windows`):
- Foco/título: `SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_NAMECHANGE)` com `WINEVENT_OUTOFCONTEXT`: sem injeção de DLL e sem admin.
- Processo: `GetWindowThreadProcessId` → `QueryFullProcessImageNameW`. Tratar o caso `ApplicationFrameHost.exe` (apps empacotados), buscando o processo da janela filha `CoreWindow`.
- Interceptação: `RegisterHotKey(MOD_CONTROL|MOD_NOREPEAT, 'V')` **só com app monitorado em foco**. **Não** usar `WH_KEYBOARD_LL`, que é o que EDR/antivírus marca como keylogger.
- Re-post: `SendInput` de Ctrl+V, com a hotkey desregistrada durante o envio.
- Clipboard: *delayed rendering* (`SetClipboardData(fmt, NULL)` + `WM_RENDERFORMAT`) para saber exatamente quando o app leu. Formatos `CF_UNICODETEXT` + `HTML Format` (CF_HTML com cabeçalho de offsets, em UTF-8).
- Marcar a escrita intermediária com `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory=0` e `CanUploadToCloudClipboard=0`.
- Uma thread dedicada com janela message-only e loop de mensagens para hotkeys, WinEvents e dono do clipboard. `OpenClipboard` com retry e backoff.

**Diferenças a tratar:**
- `ForegroundInfo` ganha o campo `elevado`; app alvo elevado → pass-through e não intercepta (o `SendInput` não chega nele).
- Conteúdo sensível: pass-through se o clipboard tiver `ExcludeClipboardContentFromMonitorProcessing`/`CanIncludeInClipboardHistory=0`.
- Guarda da restauração usa `GetClipboardSequenceNumber` no lugar do `changeCount`.
- Config em `%APPDATA%\Colai\config.toml`; regras ganham `win_exe` (ex.: `ms-teams.exe`) e `msedge.exe` na lista de navegadores.
- Distribuição: build local não recebe Mark-of-the-Web, então não aparece SmartScreen; instalador NSIS/MSI.
- Spikes: `RegisterHotKey` Ctrl+V + `SendInput`, e delayed rendering com `ms-teams.exe`, WhatsApp e Edge/Chrome; confirmar nomes de exe e títulos.
