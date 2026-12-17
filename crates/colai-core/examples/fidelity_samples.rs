//! Generates the samples for the fidelity matrix (`docs/fidelity-matrix.md`).
//!
//! ```sh
//! cargo run -p colai-core --example fidelity_samples -- docs/fidelity-samples
//! ```
//!
//! For each construct it writes `<id>.md` (source), `<id>.html` (HTML profile) and
//! `<id>.txt` (WhatsApp profile). `todas.*` has every construct together.

use std::{fs, path::PathBuf};

use colai_core::{
    CodeStyle, Format, HeadingStyle, HtmlOptions, HtmlTables, Labels, NestedLists, TextTables,
    WhatsappOptions, convert,
};

struct Sample {
    id: &'static str,
    md: &'static str,
    html: HtmlOptions,
    whatsapp: WhatsappOptions,
}

fn sample(id: &'static str, md: &'static str) -> Sample {
    Sample {
        id,
        md,
        html: HtmlOptions::default(),
        whatsapp: WhatsappOptions::default(),
    }
}

const NESTED: &str = "- Nível 1\n  - Nível 2\n    - Nível 3\n- Outro item\n";
const TABLE: &str =
    "| Tarefa | Dono | Horas |\n|:--|:-:|--:|\n| API | Ana | 12 |\n| Telas | João | 8 |\n";
const CODE: &str = "```python\ndef soma(a, b):\n    return a + b\n```\n";

fn samples() -> Vec<Sample> {
    vec![
        sample(
            "titulos",
            "# Título 1\n\n## Título 2\n\n### Título 3\n\nTexto normal.",
        ),
        Sample {
            html: HtmlOptions {
                headings: HeadingStyle::Bold,
                ..Default::default()
            },
            whatsapp: WhatsappOptions {
                uppercase_headings: true,
                ..Default::default()
            },
            ..sample(
                "titulos-negrito",
                "# Título 1\n\n## Título 2\n\nTexto normal.",
            )
        },
        sample("negrito", "Texto com **negrito** no meio."),
        sample("italico", "Texto com *itálico* no meio."),
        sample("riscado", "Texto com ~~riscado~~ no meio."),
        sample("codigo-inline", "Rode `npm test` e depois `npm run build`."),
        sample("bloco-codigo", CODE),
        Sample {
            html: HtmlOptions {
                code: CodeStyle::InlineStyled,
                ..Default::default()
            },
            ..sample("bloco-codigo-inline-styled", CODE)
        },
        sample("lista", "- um\n- dois\n- três\n"),
        sample("lista-numerada", "1. um\n2. dois\n3. três\n"),
        sample("lista-aninhada", NESTED),
        Sample {
            html: HtmlOptions {
                nested_lists: NestedLists::Flatten,
                ..Default::default()
            },
            ..sample("lista-aninhada-flatten", NESTED)
        },
        sample("task-list", "- [x] feito\n- [ ] pendente\n"),
        sample("tabela", TABLE),
        Sample {
            html: HtmlOptions {
                tables: HtmlTables::Monospace,
                ..Default::default()
            },
            whatsapp: WhatsappOptions {
                tables: TextTables::KeyValue,
                ..Default::default()
            },
            ..sample("tabela-monoespacada", TABLE)
        },
        sample(
            "link",
            "Veja a [documentação](https://example.com/docs?a=1&b=2).",
        ),
        sample("citacao", "> Uma citação com **negrito**.\n\nTexto depois."),
        sample("regra", "Antes\n\n---\n\nDepois"),
        sample(
            "acentos-emoji",
            "Ação, coração, pão de açúcar, 李小龍 e emoji 🎉👍🏽.",
        ),
        sample(
            "literais-whatsapp",
            "Literais: \\*não é negrito\\*, \\_nem itálico\\_, 5 * 3 = 15, arquivo_final_v2.txt.\n\nNo meio da pa**lav**ra.",
        ),
    ]
}

fn main() {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "docs/fidelity-samples".into()),
    );
    fs::create_dir_all(&dir).expect("create output dir");
    let labels = Labels {
        image: "imagem".into(),
    };

    let mut all = samples();
    let joined: String = all.iter().map(|s| s.md).collect::<Vec<_>>().join("\n\n");
    all.push(Sample {
        md: Box::leak(joined.into_boxed_str()),
        ..sample("todas", "")
    });

    for s in &all {
        let html = convert(s.md, &Format::Html(s.html), &labels)
            .html
            .expect("html profile");
        let text = convert(s.md, &Format::Whatsapp(s.whatsapp), &labels).plain;
        fs::write(dir.join(format!("{}.md", s.id)), s.md).unwrap();
        fs::write(dir.join(format!("{}.html", s.id)), html).unwrap();
        fs::write(dir.join(format!("{}.txt", s.id)), text).unwrap();
    }
    println!("{} samples written to {}", all.len(), dir.display());
}
