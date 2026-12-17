# Textos usados pelo lado Rust (barra de menus, notificações). As chaves são iguais em todos os idiomas.
app-name = Colaí
app-slogan = Cola aí, do jeito certo.

tray-status-active = Ativo
tray-status-active-rule = Ativo · { $rule }
tray-status-paused = Pausado
tray-status-paused-until = Pausado até { $time }
tray-status-no-permission = Precisa da permissão de Acessibilidade
tray-pause-15 = Pausar por 15 minutos
tray-pause-60 = Pausar por 1 hora
tray-pause-indefinitely = Pausar até reativar
tray-resume = Retomar
tray-undo = Desfazer última conversão
tray-settings = Configurações…
tray-quit = Sair do Colaí

notify-converted-title = Colaí
notify-converted-body = Convertido para { $rule }. { $undo } desfaz.
notify-config-error-title = Colaí: configuração inválida
notify-config-error-body = A configuração anterior continua em uso. Abra as Configurações para ver o problema.
notify-shortcut-error-title = Colaí: atalho indisponível
notify-shortcut-error-body = { $shortcut } já é usado por outro app.
notify-converted-body-no-undo = Convertido para { $rule }.

# Inserido pelos conversores no lugar de uma imagem (WhatsApp/texto puro).
label-image = imagem

tray-update-check = Procurar atualizações…
tray-update-checking = Procurando atualizações…
tray-update-available = Atualizar para a versão { $version }…
tray-update-installing = Atualizando…{ $percent }

notify-update-available-title = Colaí: atualização disponível
notify-update-available-body = A versão { $version } saiu. Abra o menu na barra de menus para atualizar.
notify-update-none = Você está na versão mais recente.
notify-updated = Atualizado para a versão { $version }.
notify-update-failed-title = Colaí: a atualização falhou

update-error-network = Não foi possível falar com o GitHub ({ $error }).
update-error-not-writable = O Colaí não consegue se substituir onde está. Mova-o para a pasta Aplicativos ou baixe a nova versão na página da release.
update-error-checksum = O download veio corrompido (o checksum não confere). Nada foi alterado.
update-error-wrong-app = A release não contém este app. Nada foi alterado.
update-error-signature = A nova versão não está assinada como esta. Nada foi alterado.
update-error-install = Não foi possível instalar a atualização: { $error }
