//! Write static images for the offline chart gallery into the requested directory.
use channelkit::{UiBlock, UiDocument};
use channelkit_charts::{Renderer, Theme, svg};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::path::PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("output directory required")?,
    );
    std::fs::create_dir_all(&dir)?;
    let doc = UiDocument::parse(include_str!("../../channelkit-web/examples/charts.json"))?;
    let renderer = Renderer::system()?;
    for node in doc.blocks {
        if let UiBlock::Plot(spec) = node.block {
            for (suffix, theme) in [("light", Theme::LIGHT), ("dark", Theme::DARK)] {
                let stem = format!("{}-{suffix}", node.id);
                std::fs::write(
                    dir.join(format!("{stem}.svg")),
                    channelkit_charts::svg_spec(&spec, theme)?,
                )?;
                std::fs::write(
                    dir.join(format!("{stem}.png")),
                    renderer.png_spec(&spec, theme, 1)?,
                )?;
            }
        } else if let UiBlock::Chart(chart) = node.block {
            for (suffix, theme) in [("light", Theme::LIGHT), ("dark", Theme::DARK)] {
                let stem = format!("{}-{suffix}", node.id);
                std::fs::write(dir.join(format!("{stem}.svg")), svg(&chart, theme)?)?;
                std::fs::write(
                    dir.join(format!("{stem}.png")),
                    renderer.png(&chart, theme, 1)?,
                )?;
            }
        }
    }
    Ok(())
}
