export const mount = "/channelkit";
export const siteRoot = "https://everruns.com" + mount;
export const publicPath = (path) => mount + path;

// One inventory drives navigation, guide generation and content negotiation.
export const groups = {
  "Start here": [
    [
      "getting-started",
      "Getting started",
      "crates/channelkit/docs/getting-started.md",
    ],
    ["channels", "Channel overview", "docs/README.md"],
    ["python", "Python", "bindings/python/README.md"],
    ["node", "Node.js", "bindings/node/README.md"],
  ],
  Channels: [
    ["slack", "Slack"],
    ["whatsapp", "WhatsApp"],
    ["discord", "Discord"],
    ["teams", "Microsoft Teams"],
    ["github", "GitHub"],
    ["linear", "Linear"],
    ["x", "X"],
    ["web", "Web"],
    ["agentmail", "AgentMail"],
  ],
  Build: [
    ["ui", "Generated UI"],
    ["charts", "Charts"],
    ["hitl", "Human approvals"],
    ["webhook-service", "Webhook service"],
    ["embedding", "Embedding"],
    ["security", "Security"],
    ["live-testing", "Live testing"],
    ["releases", "Changelog", "CHANGELOG.md"],
  ],
};
export const guides = Object.values(groups)
  .flat()
  .map(([slug, title, file]) => ({
    slug,
    title,
    file: file ?? `docs/${slug}.md`,
  }));
export const isPageRoute = (path) =>
  path === "/" || guides.some(({ slug }) => path === `/${slug}/`);
