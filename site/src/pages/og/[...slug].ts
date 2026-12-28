import { OGImageRoute } from "astro-og-canvas";
import { guides } from "../../lib/routes";
export const { getStaticPaths, GET } = await OGImageRoute({
  pages: Object.fromEntries([
    ["home", "One API for nine channels."],
    ...guides.map((g) => [g.slug, g.title]),
  ]),
  getSlug: (slug) => slug + ".png",
  getImageOptions: (_, title) => ({
    title: String(title),
    description: "Channelkit    /    channelkit.everruns.com",
    bgGradient: [
      [9, 14, 19],
      [14, 48, 47],
    ],
    border: { side: "inline-start", color: [112, 243, 207], width: 18 },
    font: {
      title: { families: ["Inter"], size: 72, color: [242, 246, 248] },
      description: { families: ["Inter"], size: 36, color: [112, 243, 207] },
    },
    padding: 90,
    fonts: ["./src/fonts/Inter-Bold.ttf"],
    format: "PNG",
  }),
});
