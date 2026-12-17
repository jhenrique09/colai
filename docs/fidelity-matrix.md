# Matriz de fidelidade

Objetivo: descobrir quais construções de markdown sobrevivem ao colar em cada app, para
definir as opções dos presets (`headings`, `tables`, `nested_lists`, `code`) e a estratégia
do perfil WhatsApp. Ver `PLAN.md` §5 (limitação 6) e §6 (Fase 0, spike 3).

## Como testar

Os arquivos de exemplo ficam em `docs/fidelity-samples/`, gerados a partir do `colai-core`:
um `.html` (perfil HTML) e um `.txt` (perfil WhatsApp/texto) por construção, mais um
arquivo com todas as construções juntas (`todas.*`). Para gerar de novo depois de mudar um
renderizador:

```sh
cargo run -p colai-core --example fidelity_samples -- docs/fidelity-samples
```

Para cada arquivo e cada app:

```sh
cd spikes
./target/debug/spike-pasteboard --html ../docs/fidelity-samples/<construcao>.html \
                                --text ../docs/fidelity-samples/<construcao>.txt --no-restore
```

1. Com o spike rodando, vá para o app e cole com ⌘V no campo de mensagem.
2. Anote o resultado na tabela e, quando o app ler os dois tipos, qual ele usou (o log mostra cada leitura).
3. Encerre o spike com Ctrl+C antes do próximo arquivo.

Para o WhatsApp, teste também só o texto (`--text` sem `--html`), que é o que o perfil `whatsapp` grava.

Legenda: ✅ igual ao esperado · ⚠️ parcial (descrever) · ❌ perdido ou quebrado · — não testado

## Perfil HTML

| Construção | Teams desktop | Teams web | Outlook | WhatsApp desktop | WhatsApp web |
|---|---|---|---|---|---|
| Títulos (`<h1>`–`<h3>`) | ⚠️ h2/h3 em negrito ok; h1 maior porém **sem negrito** (peso leve) | — | — | — | — |
| Títulos como negrito | — | — | — | — | — |
| Negrito | ✅ | — | — | — | — |
| Itálico | ✅ | — | — | — | — |
| Riscado | ✅ | — | — | — | — |
| Código inline | ✅ (caixa monoespaçada) | — | — | — | — |
| Bloco de código (`<pre>`) | ✅ bloco com borda, numeração de linhas e indentação preservada | — | — | — | — |
| Bloco de código (inline-styled) | — (a amostra `todas` usou `<pre>`) | — | — | — | — |
| Lista | ✅ | — | — | — | — |
| Lista numerada | ✅ | — | — | — | — |
| Lista aninhada (nativa) | ✅ 3 níveis com marcadores •/◦/▪ | — | — | — | — |
| Lista aninhada (flatten) | — | — | — | — | — |
| Task list (☐/☑) | ✅ (após a correção do parser) | — | — | — | — |
| Tabela (HTML) | ⚠️ bordas e cabeçalho ok; **alinhamento `text-align` ignorado** (tudo à esquerda) | — | — | — | — |
| Tabela (monoespaçada) | — | — | — | — | — |
| Link | ✅ clicável | — | — | — | — |
| Citação | ✅ bloco com barra lateral | — | — | — | — |
| Regra horizontal | ✅ | — | — | — | — |
| Acentos e emoji (UTF-8) | ✅ acentos, CJK e emoji | — | — | — | — |

**WhatsApp desktop com HTML + texto no clipboard (17/12/2026):** ele lê `public.html` primeiro e
depois `public.utf8-plain-text`, mas a mensagem mostrada vem do **texto** (a tabela saiu com o
separador `-+-`, que só existe na saída de texto). Resposta à pergunta 6 do §7: o WhatsApp Desktop
não usa o HTML colado, e o perfil `whatsapp` está certo em gravar só texto.

**Atenção:** a amostra `todas.html` usa as opções padrão em tudo, então as variantes
(inline-styled, flatten, tabela monoespaçada, títulos em negrito) só são testadas com os arquivos
individuais.

## Perfil WhatsApp (texto)

| Construção | WhatsApp desktop | WhatsApp web |
|---|---|---|
| Títulos (`*TÍTULO*`) | ✅ negrito | — |
| Negrito (`*x*`) | ✅ | — |
| Itálico (`_x_`) | ✅ | — |
| Riscado (`~x~`) | ✅ | — |
| Código inline (`` `x` ``) | ✅ monoespaçado | — |
| Bloco de código (```` ``` ````) | ✅ monoespaçado, indentação preservada | — |
| Lista (`- `) | ✅ o WhatsApp mostra como • | — |
| Lista numerada (`1. `) | ✅ | — |
| Lista aninhada (indentada) | ⚠️ legível: os subníveis ficam como `- ` indentado (o WhatsApp só converte em • no 1º nível) | — |
| Task list (☐/☑) | ✅ (após a correção do parser) | — |
| Tabela (bloco monoespaçado) | ✅ colunas alinhadas | — |
| Tabela (`campo: valor`) | — | — |
| Acentos e emoji | ✅ | — |
| Link (`texto (url)`) | ✅ url clicável | — |
| Citação (`> `) | ✅ barra lateral | — |
| Regra horizontal | ✅ `———` | — |
| `*`, `_`, `~` literais neutralizados | ✅ com sósias (`∗` `ˍ` `∼` `ˋ`), visualmente iguais e sem formatação. (U+200B **não** funciona: o WhatsApp formata mesmo assim) | — |
| Ênfase no meio de palavra removida | ✅ | — |

## Conclusões para os presets

Parcial (Teams desktop e WhatsApp desktop, 17/12/2026):

- **teams:** tudo funciona com as opções padrão, exceto o `<h1>`, que o Teams mostra grande e
  **sem negrito**. Opções: `headings = "bold"` ou um modo novo que rebaixa h1→h2 (o h2 fica bom).
  O alinhamento das colunas é ignorado (aceitável).
- **whatsapp:** só texto (o app ignora o HTML colado). Tudo ok; listas aninhadas ficam com `- `
  indentado a partir do 2º nível (aceitável). Literais neutralizados com caracteres sósias (validado).

| Preset | headings | tables | nested_lists | code | Observações |
|---|---|---|---|---|---|
| teams | | | | | |
| outlook | | | | | |
| whatsapp | — | | — | — | |
| slack | | | | | |
