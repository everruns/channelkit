import { isPageRoute, mount, publicPath, siteRoot } from "./lib/routes.js";

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.hostname === "channelkit.everruns.com") {
      return Response.redirect(siteRoot + url.pathname + url.search, 308);
    }
    if (url.pathname === mount) {
      url.pathname += "/";
      return Response.redirect(url, 308);
    }
    if (!url.pathname.startsWith(mount + "/")) {
      return new Response("Not found", { status: 404 });
    }
    // ASSETS is rooted at dist/. Strip the public prefix only for asset lookups.
    url.pathname = url.pathname.slice(mount.length);
    if (url.pathname === "/sitemap.xml") url.pathname = "/sitemap-0.xml";
    if (url.pathname.startsWith("/api/") && url.pathname.endsWith("/")) {
      url.pathname += "index.html";
      return env.ASSETS.fetch(new Request(url, request));
    }
    const canonicalPath = canonicalPagePath(url.pathname);
    if (canonicalPath && url.pathname !== canonicalPath) {
      return Response.redirect(
        new URL(publicPath(canonicalPath) + url.search, url),
        308,
      );
    }

    const markdownPath = markdownAssetPath(canonicalPath ?? url.pathname);
    const canNegotiate = request.method === "GET" || request.method === "HEAD";

    if (
      markdownPath &&
      canNegotiate &&
      prefersMarkdown(request.headers.get("Accept") ?? "")
    ) {
      const markdownUrl = new URL(markdownPath, url);
      const response = await env.ASSETS.fetch(
        new Request(markdownUrl, request),
      );
      if (response.ok) return decorate(response, canonicalPath, true);
    }

    if (canonicalPath) {
      const assetUrl = new URL(htmlAssetPath(canonicalPath), url);
      const response = await env.ASSETS.fetch(new Request(assetUrl, request));
      return decorate(response, canonicalPath);
    }

    const response = await env.ASSETS.fetch(new Request(url, request));
    if (url.pathname.endsWith("/index.md") && response.ok) {
      const page = url.pathname.slice(0, -"index.md".length);
      if (isPageRoute(page)) return decorate(response, page, true);
    }
    return response;
  },
};

export function canonicalPagePath(pathname) {
  const withoutIndex = pathname.endsWith("/index.html")
    ? pathname.slice(0, -"index.html".length)
    : pathname;
  const candidate =
    withoutIndex === "/" || withoutIndex.endsWith("/")
      ? withoutIndex
      : `${withoutIndex}/`;
  return isPageRoute(candidate) ? candidate : null;
}

export function htmlAssetPath(canonicalPath) {
  return canonicalPath === "/" ? "/index.html" : `${canonicalPath}index.html`;
}

export function markdownAssetPath(pathname) {
  const canonicalPath = canonicalPagePath(pathname);
  if (!canonicalPath) return null;
  return canonicalPath === "/" ? "/index.md" : `${canonicalPath}index.md`;
}

export function prefersMarkdown(acceptHeader) {
  const markdown = qualityFor(acceptHeader, "text/markdown", false);
  return (
    markdown > 0 && markdown >= qualityFor(acceptHeader, "text/html", true)
  );
}

function qualityFor(acceptHeader, mediaType, includeWildcards) {
  let best = 0,
    specificity = -1;
  for (const part of acceptHeader.split(",")) {
    const [rawType, ...params] = part.trim().split(";");
    if (!matches(rawType.toLowerCase(), mediaType, includeWildcards)) continue;
    const qParam = params.find((param) =>
      param.trim().toLowerCase().startsWith("q="),
    );
    const q = qParam ? Number.parseFloat(qParam.split("=")[1]) : 1;
    const rank = rawType.includes("*") ? (rawType.startsWith("*") ? 0 : 1) : 2;
    if (rank < specificity) continue;
    if (rank > specificity) best = 0;
    specificity = rank;
    if (Number.isFinite(q) && q >= 0 && q <= 1) best = Math.max(best, q);
  }
  return best;
}

function matches(candidate, mediaType, includeWildcards) {
  if (candidate === mediaType) return true;
  if (!includeWildcards) return false;
  const [candidateType, candidateSubtype] = candidate.split("/");
  const [mediaTypeType, mediaTypeSubtype] = mediaType.split("/");
  return (
    (candidateType === "*" || candidateType === mediaTypeType) &&
    (candidateSubtype === "*" || candidateSubtype === mediaTypeSubtype)
  );
}

function decorate(response, pathname, negotiated = false) {
  const headers = new Headers(response.headers);
  if (markdownAssetPath(pathname)) appendVary(headers, "Accept");
  if (negotiated) headers.set("Content-Type", "text/markdown; charset=utf-8");
  const links = discoveryLinks(pathname);
  if (links) headers.set("Link", links);
  headers.set("X-Content-Type-Options", "nosniff");
  headers.set("Referrer-Policy", "strict-origin-when-cross-origin");
  return new Response(response.body, {
    status: response.status,
    statusText: response.statusText,
    headers,
  });
}

function discoveryLinks(pathname) {
  const markdownPath = markdownAssetPath(pathname);
  if (!markdownPath) return null;
  const canonical = siteRoot + pathname;
  return [
    `<${canonical}>; rel="canonical"`,
    `<${publicPath(markdownPath)}>; rel="alternate"; type="text/markdown"`,
    `<${publicPath("/llms.txt")}>; rel="service-desc"; type="text/plain"`,
  ].join(", ");
}

function appendVary(headers, value) {
  const vary = headers.get("Vary");
  const values =
    vary?.split(",").map((item) => item.trim().toLowerCase()) ?? [];
  if (!values.includes(value.toLowerCase()))
    headers.set("Vary", vary ? `${vary}, ${value}` : value);
}
