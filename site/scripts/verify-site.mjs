import assert from "node:assert/strict";
import { readFileSync, existsSync, statSync } from "node:fs";
import { createHash } from "node:crypto";
import { guides, groups, mount } from "../src/lib/routes.js";
const dist = "dist";
const origin = "https://everruns.com/channelkit";
const read = (path) => readFileSync(dist + path, "utf8");
const index = read("/llms.txt"),
  full = read("/llms-full.txt"),
  sitemap = read("/sitemap-0.xml");
const pages = ["/", ...guides.map((g) => "/" + g.slug + "/")];
for (const path of pages) {
  const html = read(path + "index.html");
  assert(
    html.includes(`rel="canonical" href="${origin}${path}"`),
    path + " canonical",
  );
  assert(html.includes("application/ld+json"), path + " metadata");
  assert(
    html.includes(origin + path + "index.md"),
    path + " Markdown alternate",
  );
  assert(
    sitemap.includes("<loc>" + origin + path + "</loc>"),
    path + " missing from sitemap",
  );
  assert(!html.includes(origin + "/channelkit/"), path + " double prefix");
  const md = read(path + "index.md");
  assert(
    md.startsWith("# ") && !md.includes("{{renderer}}"),
    path + " Markdown",
  );
  assert(!/\]\(\/(?!channelkit\/)/.test(md), path + " unmounted Markdown link");
  if (path !== "/") {
    assert(
      index.includes(origin + path + "index.md"),
      path + " missing from llms.txt",
    );
    assert(
      full.includes(md.split("\n")[0]),
      path + " missing from llms-full.txt",
    );
  }
  for (const [, link] of html.matchAll(/(?:href|src)="(\/[^"]*)"/g)) {
    const target = new URL(link, origin);
    assert(
      target.pathname.startsWith(mount + "/"),
      path + " escaped mount: " + link,
    );
    target.pathname = target.pathname.slice(mount.length);
    const file =
      dist +
      decodeURIComponent(target.pathname) +
      (target.pathname.endsWith("/") ? "index.html" : "");
    assert(
      existsSync(file) && statSync(file).isFile(),
      path + " broken link " + link,
    );
    if (target.hash && pages.includes(target.pathname)) {
      const id = decodeURIComponent(target.hash.slice(1));
      assert(
        read(target.pathname + "index.html").includes(`id="${id}"`),
        path + " missing section " + link,
      );
    }
  }
  const card = readFileSync(
    dist + "/og/" + (path.slice(1, -1) || "home") + ".png",
  );
  assert.equal(card.readUInt32BE(16), 1200);
  assert.equal(card.readUInt32BE(20), 630);
}
for (const file of JSON.parse(read("/manifest.json")).files) {
  const bytes = readFileSync(dist + "/" + file.path);
  assert.equal(
    createHash("sha256").update(bytes).digest("hex"),
    file.sha256,
    file.path,
  );
}
for (const path of [
  "/pagefind/pagefind.js",
  "/.well-known/skills.json",
  "/channelkit-skill.zip",
  "/api/channelkit/index.html",
  "/404.html",
]) {
  assert(existsSync(dist + path), path);
}
console.log(
  `Verified ${pages.length} HTML and Markdown pairs, social cards, search, agent files, and Rust artifacts.`,
);

const favicon = read("/favicon.svg");
assert(favicon.includes("prefers-color-scheme: dark"));
for (const [, path] of read("/logo.svg").matchAll(/ d="([^"]+)"/g)) {
  assert(favicon.includes(path), "favicon must preserve Dialogue geometry");
}
for (const path of ["/logo.svg", "/logo-dark.svg", "/logo-mono.svg"]) {
  if (path !== "/logo-mono.svg")
    assert(
      read("/index.html").includes(mount + path),
      "missing homepage mark " + path,
    );
  assert(read(path).includes("Channelkit — Dialogue"));
}

const home = read("/index.html");
for (const [slug, title] of groups.Channels) {
  assert(
    home.includes(`aria-label="${title} guide"`),
    slug + " missing from channel links",
  );
  assert(
    home.includes(`href="${mount}/${slug}/"`),
    slug + " missing guide link",
  );
}

assert(home.includes("<h1>Channelkit</h1>"));
assert(home.includes('data-copy="cargo add channelkit@='));
for (const channel of ["Slack", "Discord", "WhatsApp", "Teams"]) {
  assert(home.includes(`data-channel="${channel}"`));
}
assert(sitemap.includes("<urlset") && !sitemap.includes("<sitemapindex"));
assert.equal([...sitemap.matchAll(/<loc>/g)].length, pages.length);
