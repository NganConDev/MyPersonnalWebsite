/**
 * One Lucide icon per concept (FR-006). `label` says whether the concept keeps visible text;
 * `labelKey` names its text in the locale books: `ds.*` for the shell, `portfolio.*` for the site.
 * DESIGN.md mirrors this table, and icons.test.ts keeps the two in step.
 */
export type Concept = {
  lucide: string;
  label: 'visible' | 'icon-only';
  labelKey: `${'ds' | 'portfolio' | 'ws' | 'admin'}.${string}`;
};

/**
 * FR-008: the only concepts that may appear without visible text.
 */
export const iconOnly: string[] = [
  'Copy',
  'ShowPassword',
  'HidePassword',
  'SidebarCollapse',
  'SidebarExpand',
  // Feature 005 (design review fix 18): the table's icon-only row controls.
  'Reorder',
  'MoveUp',
  'MoveDown',
  'More',
];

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
  Expand: { lucide: 'chevron-down', label: 'visible', labelKey: 'ds.mode' },
  ThemeLight: { lucide: 'sun', label: 'visible', labelKey: 'ds.light' },
  ThemeDark: { lucide: 'moon', label: 'visible', labelKey: 'ds.dark' },
  ThemeSystem: { lucide: 'monitor', label: 'visible', labelKey: 'ds.system' },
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
  Overview: { lucide: 'layout-dashboard', label: 'visible', labelKey: 'ws.overview' },
  Account: { lucide: 'user-round-cog', label: 'visible', labelKey: 'ws.account' },
  Sessions: { lucide: 'monitor-smartphone', label: 'visible', labelKey: 'ws.sessions' },
  SecurityActivity: { lucide: 'shield-check', label: 'visible', labelKey: 'ws.security' },
  SignOut: { lucide: 'log-out', label: 'visible', labelKey: 'ws.signOut' },
  Password: { lucide: 'key-round', label: 'visible', labelKey: 'ws.password' },
  Refresh: { lucide: 'refresh-cw', label: 'visible', labelKey: 'ws.overview' },
  Healthy: { lucide: 'circle-check', label: 'visible', labelKey: 'ws.overview' },
  Failed: { lucide: 'circle-x', label: 'visible', labelKey: 'ws.failed' },
  Unknown: { lucide: 'circle-question-mark', label: 'visible', labelKey: 'ws.overview' },
  Warning: { lucide: 'triangle-exclamation-point', label: 'visible', labelKey: 'ws.overview' },
  Private: { lucide: 'lock-keyhole', label: 'visible', labelKey: 'ws.privateArea' },
  RecoveryCodes: { lucide: 'life-buoy', label: 'visible', labelKey: 'ws.recoveryCode' },
  ShowPassword: { lucide: 'eye', label: 'icon-only', labelKey: 'ws.showPassword' },
  HidePassword: { lucide: 'eye-off', label: 'icon-only', labelKey: 'ws.hidePassword' },
  SidebarCollapse: {
    lucide: 'panel-left-close',
    label: 'icon-only',
    labelKey: 'ws.collapseSidebar',
  },
  SidebarExpand: { lucide: 'panel-left-open', label: 'icon-only', labelKey: 'ws.expandSidebar' },
  Server: { lucide: 'server', label: 'visible', labelKey: 'ws.api' },
  Database: { lucide: 'database', label: 'visible', labelKey: 'ws.database' },
  Loading: { lucide: 'loader-circle', label: 'visible', labelKey: 'ws.signingIn' },
  Time: { lucide: 'clock', label: 'visible', labelKey: 'ws.checkedAt' },
  Info: { lucide: 'info', label: 'visible', labelKey: 'ws.recoveryIntro' },
  Back: { lucide: 'arrow-left', label: 'visible', labelKey: 'ws.backToWebsite' },
  Portfolio: { lucide: 'briefcase-business', label: 'visible', labelKey: 'admin.portfolio' },
  Media: { lucide: 'images', label: 'visible', labelKey: 'admin.media' },
  Draft: { lucide: 'circle-dashed', label: 'visible', labelKey: 'admin.stateDraft' },
  Scheduled: { lucide: 'calendar-clock', label: 'visible', labelKey: 'admin.stateScheduled' },
  Archived: { lucide: 'archive', label: 'visible', labelKey: 'admin.stateArchived' },
  Restore: { lucide: 'rotate-ccw', label: 'visible', labelKey: 'admin.restore' },
  Public: { lucide: 'earth', label: 'visible', labelKey: 'admin.visPublic' },
  VisibilityPrivate: { lucide: 'lock', label: 'visible', labelKey: 'admin.visPrivate' },
  Preview: { lucide: 'scan-eye', label: 'visible', labelKey: 'admin.preview' },
  Upload: { lucide: 'upload', label: 'visible', labelKey: 'admin.upload' },
  DropFile: { lucide: 'file-up', label: 'visible', labelKey: 'admin.chooseFiles' },
  GridView: { lucide: 'layout-grid', label: 'visible', labelKey: 'admin.gridView' },
  ListView: { lucide: 'list', label: 'visible', labelKey: 'admin.listView' },
  Reorder: { lucide: 'grip-vertical', label: 'icon-only', labelKey: 'admin.orderCol' },
  MoveUp: { lucide: 'arrow-up', label: 'icon-only', labelKey: 'admin.moveUp' },
  MoveDown: { lucide: 'arrow-down', label: 'icon-only', labelKey: 'admin.moveDown' },
  Featured: { lucide: 'star', label: 'visible', labelKey: 'admin.featured' },
  Delete: { lucide: 'trash', label: 'visible', labelKey: 'admin.delete' },
  Save: { lucide: 'save', label: 'visible', labelKey: 'admin.saveDraft' },
  Publish: { lucide: 'send-horizontal', label: 'visible', labelKey: 'admin.publish' },
  More: { lucide: 'ellipsis', label: 'icon-only', labelKey: 'admin.moreActions' },
  Link: { lucide: 'link', label: 'visible', labelKey: 'admin.link' },
  ExternalLink: { lucide: 'external-link', label: 'visible', labelKey: 'admin.publicLink' },
  Offline: { lucide: 'cloud-off', label: 'visible', labelKey: 'admin.offline' },
  MissingImage: { lucide: 'image-off', label: 'visible', labelKey: 'admin.missingImage' },
} as const satisfies Record<string, Concept>;

export type IconName = keyof typeof inventory;
