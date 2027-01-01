import { mount } from "../../lib/routes";
import { getCollection, type CollectionEntry } from "astro:content";
export async function getStaticPaths() {
  return (await getCollection("docs")).map((entry) => ({
    params: { slug: entry.id },
    props: { entry },
  }));
}
export function GET({
  props: { entry },
}: {
  props: { entry: CollectionEntry<"docs"> };
}) {
  return new Response(
    `# ${entry.data.title}\n\n${entry.body?.replace(/\]\(\/(?!\/|channelkit\/)/g, `](${mount}/`)}\n`,
  );
}
