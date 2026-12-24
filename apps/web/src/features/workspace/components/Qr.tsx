/** The enrollment QR code as an inline SVG path (R5): the secret never leaves the page body. */
export function Qr({ size, modules }: { size: number; modules: string }) {
  const quiet = 4;
  let d = '';
  for (let i = 0; i < modules.length; i++) {
    if (modules[i] === '1') d += `M${(i % size) + quiet} ${Math.floor(i / size) + quiet}h1v1h-1z`;
  }
  const box = size + quiet * 2;
  return (
    <svg
      className="ws-qr"
      viewBox={`0 0 ${box} ${box}`}
      width={box * 5}
      height={box * 5}
      shapeRendering="crispEdges"
      aria-hidden="true"
      focusable="false"
    >
      <rect width={box} height={box} fill="#fff" />
      <path d={d} fill="#000" />
    </svg>
  );
}
