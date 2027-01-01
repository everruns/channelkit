import { mkdirSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { dirname, join } from "node:path/posix";
import { guides, publicPath } from "../src/lib/routes.js";

const dir = "src/content/docs";
rmSync(dir, { recursive: true, force: true });
mkdirSync(dir, { recursive: true });
mkdirSync("src/icons", { recursive: true });
const bySource = new Map(guides.map((g) => [g.file, g.slug]));
const demos = {
  charts:
    "[Open the interactive chart gallery](/crates/channelkit-web/examples/charts.html)",
  ui: "[Interactive release review](/examples/echo/examples/ui.html) · [Deployment playground](/crates/channelkit-web/examples/playground.html)",
};
for (const [order, { slug, title, file }] of guides.entries()) {
  const source = readFileSync("../" + file, "utf8").replace(
    /^<!--[\s\S]*?-->\s*/,
    "",
  );
  const heading = source.match(/^# (.+)/)?.[1] ?? title;
  const body = source
    .replaceAll("rust,compile_fail", "rust")
    .replaceAll(
      "https://github.com/everruns/channelkit/blob/main/docs/ui.md",
      "/ui/",
    )
    .replace(/^# .+\n+/, "")
    .split(/(^```[^\n]*\n[\s\S]*?^```.*$)/gm)
    .map((part, i) =>
      i % 2
        ? part
        : part.replace(
            /\]\((?![a-z]+:|\/|#)([^)#]+)(#[^)]*)?\)/gi,
            (_, path, fragment = "") => {
              const target = join(dirname(file), path);
              const other = bySource.get(target);
              const link = other
                ? `/${other}/`
                : target.startsWith("docs/visuals/")
                  ? publicPath("/" + target)
                  : target.endsWith(".html") || target.endsWith(".svg")
                    ? "/" + target
                    : "https://github.com/everruns/channelkit/blob/main/" +
                      target;
              return `](${link}${fragment})`;
            },
          ),
    )
    .join("");
  const meta = {
    title,
    description: `${heading} — Channelkit documentation for messaging agents.`,
    sidebar: { order },
  };
  writeFileSync(
    `${dir}/${slug}.md`,
    `---\n${Object.entries(meta)
      .map(([k, v]) => k + ": " + JSON.stringify(v))
      .join("\n")}\n---\n\n${demos[slug] ?? ""}\n\n${body}`,
  );
}
