import { guides, mount } from "../lib/routes";
export function GET() {
  return new Response(
    "# Channelkit\n\nAn embeddable Rust messaging library for agents.\n\n" +
      guides
        .map((g) => `- [${g.title}](${mount}/${g.slug}/index.md)`)
        .join("\n"),
  );
}
