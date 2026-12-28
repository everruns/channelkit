import mark from "../components/Brand.astro?raw";
export function GET() {
  return new Response(
    mark
      .replace("<svg ", '<svg xmlns="http://www.w3.org/2000/svg" ')
      .replaceAll("currentColor", "#52dbbb"),
    { headers: { "Content-Type": "image/svg+xml" } },
  );
}
