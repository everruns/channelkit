import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import worker, { canonicalPagePath, prefersMarkdown } from "./worker.js";
import { guides } from "./lib/routes.js";

const origin = "https://everruns.com/channelkit";
const fetchPage = (path, accept = "*/*", method = "GET") =>
  worker.fetch(new Request(origin + path, { method, headers: { accept } }), {
    ASSETS: {
      fetch: async (req) =>
        new Response(req.method === "HEAD" ? null : new URL(req.url).pathname),
    },
  });

test("Every public guide has a unique route under the project path", () => {
  const config = JSON.parse(readFileSync("wrangler.jsonc", "utf8"));
  assert.deepEqual(config.routes, [
    { pattern: "everruns.com/channelkit", zone_name: "everruns.com" },
    { pattern: "everruns.com/channelkit/*", zone_name: "everruns.com" },
    { pattern: "channelkit.everruns.com", custom_domain: true },
  ]);
  assert.equal(config.assets.html_handling, "none");
  assert.equal(config.assets.run_worker_first, true);
  assert.equal(new Set(guides.map((g) => g.slug)).size, guides.length);
  for (const name of readdirSync("../docs").filter((n) => n.endsWith(".md"))) {
    assert(
      guides.some((g) => g.file === "docs/" + name),
      name,
    );
  }
  for (const { slug } of guides)
    assert.equal(canonicalPagePath("/" + slug), "/" + slug + "/");
});
test("Canonical redirects retain query strings and leave assets alone", async () => {
  for (const path of ["/ui", "/ui/index.html"]) {
    const res = await fetchPage(path + "?from=test");
    assert.equal(res.status, 308);
    assert.equal(res.headers.get("Location"), origin + "/ui/?from=test");
  }
  for (const path of [
    "/missing",
    "/api/channelkit/index.html",
    "/.well-known/skills.json",
    "/pagefind/pagefind.js",
  ]) {
    assert.equal(await (await fetchPage(path)).text(), path);
  }
  assert.equal(
    await (await fetchPage("/api/channelkit/")).text(),
    "/api/channelkit/index.html",
  );
});
test("Markdown is opt-in and caches distinguish Accept", async () => {
  for (const header of [
    "*/*",
    "text/html",
    "text/markdown;q=0",
    "text/html, text/markdown;q=.3",
  ]) {
    assert.equal(prefersMarkdown(header), false);
  }
  assert(prefersMarkdown("text/html;q=0, */*, text/markdown;q=.8"));
  for (const route of ["/", "/charts/"]) {
    const html = await fetchPage(route);
    assert.equal(await html.text(), route + "index.html");
    assert.match(html.headers.get("Vary"), /Accept/);
    for (const path of [route, route + "index.md"]) {
      const md = await fetchPage(path, "text/markdown");
      assert.equal(await md.text(), route + "index.md");
      assert.match(md.headers.get("Content-Type"), /^text\/markdown/);
      assert(md.headers.get("Link").includes(origin + route));
    }
    const head = await fetchPage(route, "text/markdown", "HEAD");
    assert.equal(await head.text(), "");
    assert.match(head.headers.get("Content-Type"), /^text\/markdown/);
  }
});

test("The old hostname and bare mount redirect without losing paths or queries", async () => {
  for (const path of ["/", "/charts/?ref=old", "/index.md", "//example.org/"]) {
    const res = await worker.fetch(
      new Request("https://channelkit.everruns.com" + path),
      {},
    );
    assert.equal(res.status, 308);
    assert.equal(res.headers.get("Location"), origin + path);
  }
  assert.equal(
    (await fetchPage("?a=1")).headers.get("Location"),
    origin + "/?a=1",
  );
  assert.equal((await fetchPage("-other/")).status, 404);
  assert.equal(
    await (await fetchPage("/sitemap.xml")).text(),
    "/sitemap-0.xml",
  );
  const html = await fetchPage("/charts/");
  assert(html.headers.get("Link").includes("</channelkit/charts/index.md>"));
});
