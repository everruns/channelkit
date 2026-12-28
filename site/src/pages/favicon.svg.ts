import { readFileSync } from "node:fs";

export function GET() {
  const mark = readFileSync("../logo.svg", "utf8");
  const style = `<style>
    @media (prefers-color-scheme: dark) {
      path:first-child { stroke: #F4F7FC }
    }
  </style>`;
  return new Response(mark.replace("</svg>", style + "</svg>"), {
    headers: { "Content-Type": "image/svg+xml" },
  });
}
