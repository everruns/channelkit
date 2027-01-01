import { OGImageRoute } from "astro-og-canvas";
import { guides } from "../../lib/routes";
export const { getStaticPaths, GET } = await OGImageRoute({
  pages: Object.fromEntries([
    ["home", "Rust messaging library for AI agents"],
    ...guides.map((g) => [g.slug, g.title]),
  ]),
  getSlug: (slug) => slug + ".png",
  getImageOptions: (_, title) => ({
    title: String(title),
    description: "Channelkit    /    everruns.com/channelkit",
    bgGradient: [
      [8, 28, 63],
      [23, 48, 88],
    ],
    border: { side: "inline-start", color: [255, 202, 98], width: 18 },
    font: {
      title: { families: ["Inter"], size: 72, color: [242, 246, 248] },
      description: { families: ["Inter"], size: 36, color: [255, 202, 98] },
    },
    padding: 90,
    fonts: ["./src/fonts/Inter-Bold.ttf"],
    format: "PNG",
  }),
});
