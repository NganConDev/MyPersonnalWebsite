import { Icon, iconNames } from '../icons';
import type { Copy } from '../locales/messages';

/** Brand and icon specimen (DESIGN.md: Brand, Icons): the lockup on both canvases and the inventory. */
export function Brand({ copy }: { copy: Copy }) {
  return (
    <>
      <h3>{copy.brand}</h3>
      <div className="brand-specimen">
        {(
          [
            ['light', '/brand/lockup.png', copy.lockupLight],
            ['dark', '/brand/lockup-dark.png', copy.lockupDark],
          ] as const
        ).map(([canvas, src, label]) => (
          <figure key={canvas} data-canvas={canvas}>
            {/* eslint-disable-next-line @next/next/no-img-element */}
            <img src={src} width={240} height={138} alt="NNK, Nguyễn Nam Khánh" />
            <figcaption>{label}</figcaption>
          </figure>
        ))}
      </div>
      <h3>{copy.icons}</h3>
      <ul className="icon-specimen">
        {iconNames.map((name) => (
          <li key={name}>
            <Icon name={name} />
            <code>{name}</code>
          </li>
        ))}
      </ul>
    </>
  );
}
