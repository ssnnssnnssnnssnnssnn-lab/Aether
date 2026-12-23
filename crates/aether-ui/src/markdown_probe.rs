//! Temporary probe: prints inline parse + galley layout results for review.

#[cfg(test)]
mod tests {
    use crate::markdown;
    use eframe::egui;

    #[test]
    fn probe_segs() {
        for input in [
            "omg code blocks render <t:1765296000:R>",
            "nice! does it also resume sessions now or is it still a fresh identify?",
            "later today I think — enter-to-send is already wired up, shift+enter makes a newline",
            "@everyone don't forget to star the repo if Aether works on your machine ⭐",
        ] {
            let segs = markdown::inline(input, 0);
            println!("INPUT: {input:?}");
            for s in &segs {
                println!("   {:?} -> {:?}", s.style, s.text);
            }
        }
    }

    #[test]
    fn probe_galley() {
        let segs = markdown::inline("omg code blocks render <t:1765296000:R>", 0);
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::default());
        egui::__run_test_ui(|ui| {
            let job = crate::markdown::build_job_probe(&segs, 600.0);
            println!("JOB TEXT: {:?}", job.text);
            let galley = ui.painter().layout_job(job);
            for (i, row) in galley.rows.iter().enumerate() {
                let text: String = row.glyphs.iter().map(|g| g.chr).collect();
                let first = row.glyphs.first().map(|g| (g.chr, g.pos.x));
                let last = row.glyphs.last().map(|g| (g.chr, g.pos.x));
                println!("row {i}: first={first:?} last={last:?} width={} glyphs={:?}", row.rect().width(), text);
            }
        });
    }
}