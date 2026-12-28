use super::{Renderer, Theme, escape};
use channelkit::{Chart, Content, Error, Provider, Result, Ui, UiBlock};
use std::fmt::Write;

/// Prepared data only. Hosts authorize each destination and own all external effects.
pub enum Delivery {
    Message(Content),
    /// Use the provider's existing upload API, retaining the returned file or media ID.
    Upload {
        png: Vec<u8>,
        description: String,
    },
    Email {
        text: String,
        html: String,
    },
}

fn hosted(raw: &str) -> Result<String> {
    let url = url::Url::parse(raw).map_err(|_| Error::InvalidInput("chart URL"))?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || raw.chars().any(|c| c.is_control() || c.is_whitespace())
        || url.as_str().len() > 2000
    {
        return Err(Error::InvalidInput("chart URL"));
    }
    Ok(url.to_string().replace('(', "%28").replace(')', "%29"))
}

impl Renderer {
    /// The optional HTTPS URL must come from trusted host configuration, never generated input.
    /// Web requires a structured sink. Email bodies require a host-owned envelope.
    pub fn prepare(
        &self,
        provider: Provider,
        chart: &Chart,
        theme: Theme,
        hosted_png: Option<&str>,
    ) -> Result<Delivery> {
        use Provider::*;
        let description = chart.summary()?;
        let url = hosted_png.map(hosted).transpose()?;
        let message = match (provider, url) {
            (Web, _) => Content::Ui(Ui::builder().chart(chart.clone()).build()?),
            (Slack | Whatsapp, None) | (Whatsapp, Some(_)) => {
                return Ok(Delivery::Upload {
                    png: self.png(chart, theme, 1)?,
                    description,
                });
            }
            (Slack | Teams | Discord, Some(url)) => Content::Ui(Ui::new(vec![
                UiBlock::Image {
                    url,
                    alt: chart.title.clone(),
                },
                UiBlock::Text(description),
            ])?),
            (Github | Linear, url) => {
                let image = url
                    .map(|link| format!("![Chart]({link})\n\n"))
                    .unwrap_or_default();
                Content::Markdown(format!("{image}{}", chart.markdown_table()?))
            }
            (Agentmail, url) => {
                let mut html = format!("<h2>{}</h2>", escape(&chart.title));
                if let Some(link) = url {
                    write!(
                        html,
                        "<img src=\"{}\" alt=\"Chart\"/>",
                        escape(&link).replace('"', "&quot;")
                    )
                    .unwrap();
                }
                html.push_str("<table><thead><tr><th>Label</th>");
                for s in &chart.series {
                    write!(html, "<th>{}</th>", escape(&s.name)).unwrap();
                }
                html.push_str("</tr></thead><tbody>");
                for (i, label) in chart.labels.iter().enumerate() {
                    write!(html, "<tr><th>{}</th>", escape(label)).unwrap();
                    for s in &chart.series {
                        write!(
                            html,
                            "<td>{}</td>",
                            escape(&chart.display_value(s.values[i]))
                        )
                        .unwrap();
                    }
                    html.push_str("</tr>");
                }
                html.push_str("</tbody></table>");
                if let Some(value) = chart.threshold {
                    write!(
                        html,
                        "<p>Threshold: {}</p>",
                        escape(&chart.display_value(value))
                    )
                    .unwrap();
                }
                return Ok(Delivery::Email {
                    text: chart.markdown_table()?,
                    html,
                });
            }
            (X, Some(link)) => Content::Text(format!("{} {link}", chart.title)),
            (X | Discord | Teams, None) => Content::Text(description),
        };
        message.validate()?;
        Ok(Delivery::Message(message))
    }
}
