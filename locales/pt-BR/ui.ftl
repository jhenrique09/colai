# Textos da janela de configurações (Svelte). Mantenha as chaves idênticas em todos os idiomas.
# A interface também usa app-name, app-slogan e tray-* de app.ftl.

## Comum
add = Adicionar
save = Salvar
cancel = Cancelar
delete = Apagar
back = Voltar
next = Continuar
loading = Carregando…
saving = Salvando…
mock-mode = Modo de prévia: rodando no navegador com dados fictícios.
status-pause = Pausar

## Navegação
nav-apps = Apps monitorados
nav-profiles = Formatos
nav-general = Geral
nav-permissions = Permissões
nav-diagnostics = Diagnóstico

## Erros ao salvar
save-error-title = Estas alterações não foram salvas:
save-error-hint = Suas edições continuam aqui. Corrija e o Colaí salva de novo sozinho.
save-retry = Tentar de novo
save-discard = Descartar alterações
disk-error-title = O config.toml tem um erro, então o Colaí continua com as configurações anteriores:

## Apps
apps-intro = O Colaí só converte Markdown quando você cola em um destes apps.
apps-add = Adicionar app…
apps-empty = Nenhum app ainda. Adicione um para começar a converter.
apps-order-hint = Se duas regras combinarem com a mesma janela, vence a que está mais acima. As setas reordenam dentro de cada seção.
apps-in-front = em uso agora
apps-move-up = Mover { $name } para cima
apps-move-down = Mover { $name } para baixo
apps-profile-for = Formato para { $name }
apps-enabled-for = Converter no { $name }
apps-edit = Editar { $name }
apps-delete = Apagar { $name }
apps-delete-title = Apagar “{ $name }”?
apps-delete-body = O Colaí vai parar de converter neste app. Você pode adicioná-lo de novo depois.

group-chat = Conversas
group-email = E-mail
group-browser = No navegador
group-other = Outros
group-chat-all = Todos os apps de conversa
group-email-all = Todos os apps de e-mail
group-browser-all = Todos os sites
group-other-all = Todos os outros apps
onboarding-apps-enabled-count = { $on } de { $total } ativados
onboarding-apps-choose = Escolher…
onboarding-apps-hide = Ocultar

## Adicionar app
add-app-title = Adicionar app
add-app-tab-running = Abertos
add-app-tab-capture = Capturar
add-app-tab-manual = Manual
add-app-filter = Filtrar apps
add-app-none = Nenhum app aberto corresponde.
add-app-capture-help = Clique em Começar e mude para o app (ou aba do navegador) em até 3 segundos. O Colaí registra qual app está na frente.
add-app-capture-start = Começar
add-app-capture-again = Capturar de novo
add-app-capture-failed = O Colaí ainda estava na frente. Tente de novo e mude para o outro app durante a contagem.
add-app-browser-hint = É um navegador: a regra só vale para abas cujo título contém este texto.
add-app-bundle = Identificador (bundle id)
add-app-bundle-hint = Descubra com: osascript -e 'id of app "Nome"'

## Regra
rule-dialog-add-title = Nova regra
rule-dialog-edit-title = Editar regra
rule-name = Nome
rule-enabled = Converter neste app
rule-profile = Formato
rule-always-convert = Sempre converter
rule-always-convert-hint = Ignora a detecção de Markdown: converte qualquer texto colado aqui.
rule-apps = Apps
rule-add-bundle = Adicionar bundle
rule-remove-bundle = Remover { $bundle }
rule-process = Nomes de processo
rule-process-hint = Opcional, separados por vírgula.
rule-title = Título da janela
rule-title-contains = Título contém
rule-title-regex = Título combina (regex)
rule-title-hint = Opcional. Útil para navegadores, ex.: “WhatsApp” só converte na aba do WhatsApp Web. Maiúsculas são ignoradas.
rule-error-name-empty = Dê um nome à regra.
rule-error-name-taken = Já existe outra regra com este nome.
rule-error-no-app = Adicione pelo menos um bundle id ou nome de processo.
rule-error-regex = Esta expressão regular é inválida.

## Formatos
profiles-intro = Um formato decide o que o app de destino recebe. Cada app monitorado usa um.
profiles-add = Novo formato
profiles-delete = Apagar formato
profiles-delete-blocked = Em uso por { $rules }. Troque o formato desses apps antes.
profiles-delete-title = Apagar o formato “{ $name }”?
profiles-delete-body = Não dá para desfazer, mas “Restaurar padrões” em Geral traz de volta os formatos originais.
profiles-rename = Renomear
profiles-rename-hint = Os apps que usam este formato também são atualizados.
profiles-used-by = Usado por { $rules }
profiles-unused = Nenhum app usa
profiles-empty = Nenhum formato. Crie um com +.
profile-name = Nome
profile-format = Saída
profile-error-name-empty = Dê um nome ao formato.
profile-error-name-taken = Já existe um formato com este nome.
profile-restore = Restaurar área de transferência
profile-restore-hint = Devolve seu texto original para a área de transferência depois de colar.
format-html = Texto formatado (HTML)
format-whatsapp = WhatsApp
format-plain = Texto simples
format-passthrough = Não converter
format-plain-hint = Remove os símbolos de Markdown e mantém o texto legível.
format-passthrough-hint = Cola o texto original sem mudanças.
format-telegram = Telegram
format-telegram-hint = **negrito**, __itálico__, ~~riscado~~ e marcadores • que o Telegram formata ao enviar.
format-desc-html = Texto formatado: negrito, listas e tabelas
format-desc-whatsapp = Formatação do WhatsApp (*negrito*, _itálico_)
format-desc-telegram = Formatação do Telegram (**negrito**, __itálico__)
format-desc-plain = Texto puro, sem símbolos de Markdown
format-desc-passthrough = Cola sem alterar
format-desc-missing = O formato “{ $profile }” não existe
scope-browser-title = No navegador, abas com “{ $text }” no título
scope-title = Janelas com “{ $text }” no título

opt-headings = Títulos
opt-headings-hint = Alguns apps (Teams) mostram títulos como texto comum.
opt-headings-native = Títulos
opt-headings-bold = Parágrafo em negrito
opt-tables = Tabelas
opt-tables-hint = Como as tabelas são coladas.
opt-tables-html = Tabela
opt-tables-monospace = Texto monoespaçado
opt-tables-key_value = Linhas chave: valor
opt-nested_lists = Listas aninhadas
opt-nested_lists-hint = Achate se o app quebrar a indentação.
opt-nested_lists-native = Aninhadas
opt-nested_lists-flatten = Achatar
opt-code = Blocos de código
opt-code-hint = Estilos inline ajudam apps que descartam <pre>.
opt-code-pre = Bloco de código
opt-code-inline_styled = Texto estilizado
opt-literal_markers = * _ ~ ` literais
opt-literal_markers-hint = Caracteres parecidos impedem o app de formatar símbolos que não eram Markdown.
opt-literal_markers-lookalike = Parecidos
opt-literal_markers-keep = Manter
opt-uppercase_headings = Títulos em maiúsculas
opt-uppercase_headings-hint = Títulos viram negrito em maiúsculas.
opt-rich_text = Copiar também como texto formatado
opt-rich_text-hint = Também copia como texto formatado, para versões do Telegram que mantêm a formatação colada.

## Prévia
preview-title = Prévia
preview-input = Markdown para pré-visualizar
preview-copy = Copiar resultado
preview-copied = Copiado
preview-show-text = Ver texto
preview-show-rendered = Ver formatado
preview-would-convert = Seria convertido
preview-would-not-convert = Seria colado sem mudanças (pouco Markdown)
preview-score = pontuação { $score }
preview-sample =
    # Status da semana
    A versão **1.4** está _quase_ pronta:

    - Corrigido o bug do `login`
    - [x] Testes passando
    - [ ] Documentação

    | Área | Responsável |
    |------|-------------|
    | API  | Ana         |

    > Lançar na sexta.

## Geral
general-language = Idioma
lang-auto = Padrão do sistema
lang-pt-BR = Português (Brasil)
lang-en = English
general-launch-at-login = Abrir ao iniciar sessão
general-notify-converted = Avisar quando colar texto convertido
general-notify-converted-hint = Mostra uma notificação com o atalho para desfazer.
general-notify-first-only = Só na primeira vez em cada app
general-notify-first-only-hint = Depois converte em silêncio naquele app.
general-sensitivity = Detecção de Markdown
sensitivity-low = Rigorosa
sensitivity-medium = Equilibrada
sensitivity-high = Ansiosa
sensitivity-low-hint = Converte só textos que são claramente Markdown.
sensitivity-medium-hint = Recomendada.
sensitivity-high-hint = Converte mesmo com um único negrito ou lista.
general-shortcuts = Atalhos
general-shortcuts-hint = Clique em um atalho e pressione a nova combinação. Ela precisa incluir ⌘, ⌃ ou ⌥. Esc cancela.
shortcut-paste_raw = Colar sem converter
shortcut-paste_raw-hint = Cola o texto original uma vez.
shortcut-undo_last = Desfazer última conversão
shortcut-undo_last-hint = Troca o texto convertido pelo original.
shortcut-toggle_pause = Pausar ou retomar
shortcut-toggle_pause-hint = Desliga o Colaí até você pressionar de novo.
shortcut-none = Nenhum
shortcut-recording = Pressione as teclas…
shortcut-clear = Remover atalho { $name }
shortcut-needs-modifier = Inclua ⌘, ⌃ ou ⌥.
shortcut-unsupported-key = Use uma letra ou um dígito.
general-config-file = Arquivo de configuração
general-open-folder = Mostrar no Finder
general-restore-defaults = Restaurar padrões
general-restore-defaults-hint = Apps, formatos, atalhos e opções voltam ao que vinha com o Colaí.
general-restore-title = Restaurar as configurações padrão?
general-restore-body = Seus apps, formatos e atalhos serão substituídos. Não dá para desfazer.

## Atualizações
updates-title = Atualizações
updates-latest = Você está na versão mais recente
updates-checked-at = verificado às { $time }
updates-check-now = Procurar agora
updates-checking = Procurando atualizações…
updates-available = Versão { $version } disponível
updates-beta = beta
updates-notes = Novidades da versão
updates-install = Atualizar e reiniciar
updates-download = Baixar na página da release
updates-whats-new = Ver novidades
updates-manual-hint = A instalação automática funciona quando o Colaí está na pasta Aplicativos.
updates-downloading = Baixando { $version }…
updates-verifying = Verificando e instalando…
updates-progress = Progresso da atualização
updates-auto = Procurar atualizações automaticamente
updates-auto-hint = Ao abrir e a cada 6 horas. Instalar sempre pede confirmação.
updates-prereleases = Incluir versões beta
updates-prereleases-hint = Recebe novidades antes, com mais chance de bugs.
general-version = Colaí { $version }

## Permissões
perm-accessibility = Acessibilidade
perm-granted = Permitido. O Colaí pode interceptar o ⌘V nos apps monitorados.
perm-missing = Ainda não permitido. O Colaí não consegue converter nada.
perm-request = Permitir…
perm-open-settings = Abrir Ajustes do Sistema
perm-why = O macOS exige esta permissão para o Colaí ouvir o ⌘V e colar por você. O Colaí só age nos apps que você escolheu.
perm-steps = Em Ajustes do Sistema › Privacidade e Segurança › Acessibilidade, ative o Colaí. Esta página se atualiza sozinha.
perm-secure-input-title = Campos de senha
perm-secure-input = Enquanto um campo de senha está em foco (Entrada Segura), o macOS esconde as teclas de todos os apps. O Colaí então cola seu texto sem mudanças.
perm-privacy-title = Privacidade
perm-privacy = A conversão acontece no seu Mac. O Colaí nunca envia, guarda ou registra o que você copia.

## Diagnóstico
diag-intro = As últimas 200 colagens em apps monitorados, para entender por que algo foi ou não convertido.
diag-empty = Nada ainda. Cole com ⌘V em um app monitorado e aparece aqui.
diag-no-content = Só guardamos tamanhos e tempos, nunca o texto colado nem títulos de janela.
diag-logs-title = Logs
diag-logs-hint = Anexe-os a um relato de bug. Eles não contêm texto copiado nem títulos de janela.
diag-open-logs = Abrir pasta de logs
diag-today = Hoje
diag-unknown-app = App desconhecido
diag-profile = formato { $profile }
diag-score = pontuação { $score }
diag-size = { $chars } caract. → { $bytes } bytes
diag-ms = { $ms } ms
diag-reads = { $count ->
    [one] 1 leitura
   *[other] { $count } leituras
}
diag-restored-yes = área de transf. restaurada ✓
diag-restored-no = restauração pulada (você copiou de novo)
outcome-converted = Convertido
outcome-passed_through = Sem mudanças
outcome-pasted_raw = Colado sem converter
outcome-undone = Desfeito
outcome-nothing_to_undo = Nada a desfazer
reason-paused = pausado
reason-no_rule = sem regra
reason-secure_input = campo de senha
reason-no_text = sem texto
reason-sensitive = marcado como sensível
reason-already_converted = já convertido
reason-has_rich_text = já formatado
reason-not_markdown = não é Markdown
reason-passthrough_profile = formato “não converter”
reason-watchdog = demorou demais
reason-converter_panicked = erro interno

## Primeiros passos
onboarding-progress = Passo { $step } de { $total }
onboarding-step-language = Idioma
onboarding-step-permission = Permissão
onboarding-step-apps = Apps
onboarding-step-test = Teste
onboarding-welcome = Boas-vindas ao Colaí
onboarding-welcome-body = Copie Markdown do ChatGPT, do Claude ou do seu editor e cole já formatado no Teams, no WhatsApp e em outros apps.
onboarding-permission-title = Uma permissão
onboarding-permission-body = O Colaí precisa de Acessibilidade para capturar o ⌘V nos apps que você escolher.
onboarding-apps-title = Onde o Colaí deve converter?
onboarding-apps-body = Em todo o resto, o ⌘V continua exatamente como é.
onboarding-apps-later = Você pode mudar isso quando quiser em Apps monitorados.
onboarding-test-title = Teste
onboarding-test-step1 = Copie o exemplo abaixo.
onboarding-test-step2 = Abra o Teams ou o WhatsApp e cole em uma conversa com ⌘V (não precisa enviar).
onboarding-test-step3 = Volte aqui.
onboarding-test-copy = Copiar exemplo
onboarding-test-sample =
    ## Teste do Colaí
    Cole isto no **Teams** ou no **WhatsApp**:
    - um item em _itálico_
    - outro com `código`
onboarding-test-waiting = Esperando uma colagem…
onboarding-test-success = Funcionou no { $rule }!
onboarding-test-simulate = Simular uma colagem
onboarding-finish = Concluir
onboarding-skip-test = Pular e concluir
