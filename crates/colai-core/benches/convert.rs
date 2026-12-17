//! Budget from docs/PLAN.md: < 5 ms to convert 100 KB.
//! Run with `cargo bench -p colai-core`.

use colai_core::{Format, HtmlOptions, Labels, WhatsappOptions, convert, detect};
use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;

fn sample_100kb() -> String {
    let unit = include_str!("../tests/fixtures/chatgpt_answer.md");
    let mut s = String::with_capacity(110_000);
    while s.len() < 100_000 {
        s.push_str(unit);
        s.push_str("\n\n");
    }
    s
}

fn bench(c: &mut Criterion) {
    let text = sample_100kb();
    let labels = Labels::default();
    c.bench_function("detect 100KB", |b| b.iter(|| detect(black_box(&text))));
    c.bench_function("html 100KB", |b| {
        b.iter(|| {
            convert(
                black_box(&text),
                &Format::Html(HtmlOptions::default()),
                &labels,
            )
        })
    });
    c.bench_function("whatsapp 100KB", |b| {
        b.iter(|| {
            convert(
                black_box(&text),
                &Format::Whatsapp(WhatsappOptions::default()),
                &labels,
            )
        })
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
