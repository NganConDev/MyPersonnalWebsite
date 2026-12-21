/** The design system's public interface for feature code (Feature 003 plan §3). */
export { Shell, type ShellProps } from './shell/Shell';
export type { NavItem } from './shell/Navigation';
export { Container, ReadingColumn, Section } from './components/Layout';
export { Heading, Caption } from './components/Typography';
export { Button, TextLink } from './components/Actions';
export { Feedback } from './components/Feedback';
export { initialAppearance } from './access';
export { validLocale, type Locale } from './locales/location';
export { dictionaries as designCopy } from './locales/messages';
export { languages, type Mode } from './preferences';
