/**
 * One Lucide icon per concept (FR-006). `label` says whether the concept keeps visible text;
 * `labelKey` names its text in the locale books: `ds.*` for the shell, `portfolio.*` for the site.
 * DESIGN.md mirrors this table, and icons.test.ts keeps the two in step.
 */
export type Concept = {
  lucide: string;
  label: 'visible' | 'icon-only';
  labelKey: `${'ds' | 'portfolio'}.${string}`;
};

/**
 * FR-008: the only concepts that may appear without visible text. Theme options are icon-only
 * in the wide masthead; the compact menu shows their text.
 */
export const iconOnly: string[] = ['Copy', 'ThemeLight', 'ThemeDark', 'ThemeSystem'];

export const inventory = {
  Home: { lucide: 'house', label: 'visible', labelKey: 'portfolio.homeTitle' },
  Projects: { lucide: 'folder-kanban', label: 'visible', labelKey: 'portfolio.projects' },
  Experience: { lucide: 'briefcase-business', label: 'visible', labelKey: 'portfolio.experience' },
  About: { lucide: 'user-round', label: 'visible', labelKey: 'portfolio.about' },
  Contact: { lucide: 'mail', label: 'visible', labelKey: 'portfolio.contact' },
  Resume: { lucide: 'file-text', label: 'visible', labelKey: 'portfolio.resume' },
  Menu: { lucide: 'menu', label: 'visible', labelKey: 'ds.menu' },
  Close: { lucide: 'x', label: 'visible', labelKey: 'ds.menu' },
  Language: { lucide: 'languages', label: 'visible', labelKey: 'ds.language' },
  ThemeLight: { lucide: 'sun', label: 'icon-only', labelKey: 'ds.light' },
  ThemeDark: { lucide: 'moon', label: 'icon-only', labelKey: 'ds.dark' },
  ThemeSystem: { lucide: 'monitor', label: 'icon-only', labelKey: 'ds.system' },
  ResumeView: { lucide: 'eye', label: 'visible', labelKey: 'portfolio.view' },
  ResumeDownload: { lucide: 'download', label: 'visible', labelKey: 'portfolio.download' },
  Copy: { lucide: 'copy', label: 'icon-only', labelKey: 'portfolio.copy' },
  Copied: { lucide: 'check', label: 'visible', labelKey: 'portfolio.copied' },
  CopyFailed: {
    lucide: 'circle-exclamation-point',
    label: 'visible',
    labelKey: 'portfolio.copyFailed',
  },
  Email: { lucide: 'at-sign', label: 'visible', labelKey: 'portfolio.email' },
  External: { lucide: 'arrow-up-right', label: 'visible', labelKey: 'portfolio.external' },
  BackToTop: { lucide: 'arrow-up', label: 'visible', labelKey: 'portfolio.back' },
  Role: { lucide: 'id-card', label: 'visible', labelKey: 'portfolio.role' },
  Period: { lucide: 'calendar-days', label: 'visible', labelKey: 'portfolio.period' },
  Team: { lucide: 'users-round', label: 'visible', labelKey: 'portfolio.team' },
  Technologies: { lucide: 'layers', label: 'visible', labelKey: 'portfolio.technologies' },
  NotFound: { lucide: 'search-x', label: 'visible', labelKey: 'portfolio.notFoundTitle' },
} as const satisfies Record<string, Concept>;

export type IconName = keyof typeof inventory;
