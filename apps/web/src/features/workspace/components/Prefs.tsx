import { designCopy } from '@/features/design-system';
import { Appearance } from '@/features/design-system/shell/Appearance';
import { Icon } from '@/features/design-system/icons';
import { LanguageSwitch } from '@/features/design-system/shell/LanguageSwitch';
import { initialAppearance } from '@/features/design-system/access';

import type { Copy } from '../server';

/** The shared compact language and appearance dropdowns (003A), in the workspace scope. */
export async function Prefs({
  lang,
  t,
  compact,
}: {
  lang: 'en' | 'vi';
  t: Copy;
  compact?: boolean;
}) {
  const mode = await initialAppearance();
  const ds = designCopy[lang];
  return (
    <div className={compact ? 'preferences ws-prefs compact' : 'preferences ws-prefs'}>
      <LanguageSwitch
        locale={lang}
        label={t.language}
        scope="workspace"
        icon={<Icon name="Language" />}
        expand={<Icon name="Expand" />}
      />
      <Appearance
        initial={mode}
        labels={{ mode: ds.mode, system: ds.system, light: ds.light, dark: ds.dark }}
        icons={{
          system: <Icon name="ThemeSystem" />,
          light: <Icon name="ThemeLight" />,
          dark: <Icon name="ThemeDark" />,
        }}
        expand={<Icon name="Expand" />}
      />
    </div>
  );
}
