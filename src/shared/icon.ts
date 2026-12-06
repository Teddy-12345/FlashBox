// Teddy-personal 原始 SVG 图标，保留路径及光学视框。
const files = import.meta.glob<string>("../../assets/icons/*.svg", {
  query: "?raw",
  import: "default",
  eager: true,
});
export function icon(name: string, className = ""): string {
  const raw = files[`../../assets/icons/${name}.svg`];
  if (!raw) return "";
  return raw.replace(/<svg([^>]*)>/, (_match, attributes: string) => {
    const clean = attributes.replace(/\s(?:width|height|viewBox)="[^"]*"/g, "");
    const fill = clean.includes("fill=") ? "" : ' fill="currentColor"';
    return `<svg${clean}${fill} class="icon ${name === 'star' || name === 'star_filled' ? 'favorite-star ' : ''}${className}" viewBox="24 24 144 144" aria-hidden="true" focusable="false">`;
  });
}
export function iconButton(
  name: string,
  label: string,
  action: string,
  extra = "",
): string {
  return `<button type="button" class="btn-ghost icon-button" data-action="${action}" aria-label="${label}" ${extra}>${icon(name)}</button>`;
}
