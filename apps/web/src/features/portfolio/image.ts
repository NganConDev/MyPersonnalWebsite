/** `<img>` attributes for a served image: the API's own width variants as a srcset (R9). */
export type ImageSource = {
  url: string;
  width: number;
  height: number;
  variants?: { width: number; url: string }[];
};

/** Width the default source targets: the reading column at 1x-2x. */
const TARGET = 960;

export function imageAttrs(m: ImageSource, sizes: string) {
  const variants = [...(m.variants ?? [])].sort((a, b) => a.width - b.width);
  if (variants.length === 0) return { src: m.url, width: m.width, height: m.height };
  const src = variants.find((v) => v.width >= TARGET) ?? variants[variants.length - 1]!;
  return {
    src: src.url,
    srcSet: variants.map((v) => `${v.url} ${v.width}w`).join(', '),
    sizes,
    width: m.width,
    height: m.height,
  };
}
