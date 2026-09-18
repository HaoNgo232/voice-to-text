import postcss, { type Container, type Document, type Rule } from 'postcss';
import { CssToTailwindTranslator } from 'css-to-tailwind-translator';

export interface ComponentGroup {
  base: string;
  hover?: string;
  active?: string;
  focus?: string;
  disabled?: string;
  media: Record<string, string>;
  modifiers: Record<string, string>;
  combined: string;
}

export interface CssDictionary {
  flat: Record<string, string>;
  grouped: Record<string, ComponentGroup>;
}

export interface ParseOptions {
  customTheme?: Record<string, Record<string, string>>;
}

const DEFAULT_COLOR_VARS = [
  'var(--bg-canvas)',
  'var(--bg-surface)',
  'var(--bg-surface-elevated)',
  'var(--bg-surface-hover)',
  'var(--border-subtle)',
  'var(--border-light)',
  'var(--border-focus)',
  'var(--text-primary)',
  'var(--text-secondary)',
  'var(--text-muted)',
  'var(--pastel-red-bg)',
  'var(--pastel-red-text)',
  'var(--pastel-red-border)',
  'var(--pastel-blue-bg)',
  'var(--pastel-blue-text)',
  'var(--pastel-blue-border)',
  'var(--pastel-green-bg)',
  'var(--pastel-green-text)',
  'var(--pastel-green-border)',
  'var(--pastel-yellow-bg)',
  'var(--pastel-yellow-text)',
  'var(--pastel-yellow-border)',
];

function buildCustomTheme(): Record<string, Record<string, string>> {
  const colorMap: Record<string, string> = {};
  const bgMap: Record<string, string> = {};
  const borderMap: Record<string, string> = {};

  for (const v of DEFAULT_COLOR_VARS) {
    colorMap[v] = `text-[${v}]`;
    bgMap[v] = `bg-[${v}]`;
    borderMap[v] = `border-[${v}]`;
  }

  return {
    color: colorMap,
    'background-color': bgMap,
    'border-color': borderMap,
  };
}

function getMediaPrefix(mediaParams: string): string {
  const trimmed = mediaParams.replace(/\s+/g, '');
  if (trimmed.includes('max-width:1023px')) return 'max-lg:';
  if (trimmed.includes('max-width:767px')) return 'max-md:';
  if (trimmed.includes('max-width:639px')) return 'max-sm:';
  if (trimmed.includes('min-width:640px')) return 'sm:';
  if (trimmed.includes('min-width:768px')) return 'md:';
  if (trimmed.includes('min-width:1024px')) return 'lg:';
  if (trimmed.includes('min-width:1280px')) return 'xl:';
  return `@media(${mediaParams.trim()}):`;
}

function normalizeTailwind(twString: string): string {
  return twString
    .replace(/\s+/g, ' ')
    .replace(/border-\[1px\] border-solid/g, 'border')
    .replace(/rounded-\[9999px\]/g, 'rounded-full')
    .replace(/rounded-\[50%\]/g, 'rounded-full')
    .trim();
}

function prefixClasses(classesStr: string, prefix: string): string {
  if (!classesStr.trim()) return '';
  return classesStr
    .split(' ')
    .filter(Boolean)
    .map((cls) => (cls.startsWith(prefix) ? cls : `${prefix}${cls}`))
    .join(' ');
}

export function parseCssToDictionary(cssContent: string, options?: ParseOptions): CssDictionary {
  const customTheme = options?.customTheme ?? buildCustomTheme();
  const root = postcss.parse(cssContent);

  const flat: Record<string, string> = {};
  const grouped: Record<string, ComponentGroup> = {};

  root.walkRules((rule: Rule) => {
    // Skip keyframes rules
    let parent: Container | Document | undefined = rule.parent;
    let isKeyframe = false;
    let mediaPrefix = '';
    let mediaKey = '';

    while (parent) {
      if (parent.type === 'atrule' && (parent as unknown as { name: string }).name === 'keyframes') {
        isKeyframe = true;
        break;
      }
      if (parent.type === 'atrule' && (parent as unknown as { name: string }).name === 'media') {
        const params = (parent as unknown as { params: string }).params;
        mediaPrefix = getMediaPrefix(params);
        mediaKey = `@${mediaPrefix.replace(':', '')}`;
      }
      parent = parent.parent;
    }

    if (isKeyframe) return;

    // Check for declarations that translator might miss (such as color: var(--...))
    const extraClasses: string[] = [];
    rule.walkDecls((decl) => {
      const val = decl.value.trim();
      if (decl.prop === 'color' && val.startsWith('var(')) {
        extraClasses.push(`text-[${val}]`);
      } else if (decl.prop === 'border-color' && val.startsWith('var(')) {
        extraClasses.push(`border-[${val}]`);
      }
    });

    const ruleCss = rule.toString();
    const transRes = CssToTailwindTranslator(ruleCss, { customTheme });
    let twClasses = '';
    if (transRes.code === 'OK' && transRes.data.length > 0) {
      twClasses = transRes.data.map((d) => d.resultVal).join(' ');
    }

    // Combine extra classes if not already present
    for (const extra of extraClasses) {
      if (!twClasses.includes(extra)) {
        twClasses = `${twClasses} ${extra}`.trim();
      }
    }

    twClasses = normalizeTailwind(twClasses);
    if (!twClasses) return;

    // Handle individual selectors (if comma separated)
    const selectors = rule.selector.split(',').map((s) => s.trim());
    for (const rawSel of selectors) {
      let finalTw = twClasses;
      const isHover = rawSel.includes(':hover');
      const isActive = rawSel.includes(':active');
      const isDisabled = rawSel.includes(':disabled');
      const isFocus = rawSel.includes(':focus');

      if (isHover && !finalTw.includes('hover:')) {
        finalTw = prefixClasses(finalTw, 'hover:');
      } else if (isActive && !finalTw.includes('active:')) {
        finalTw = prefixClasses(finalTw, 'active:');
      } else if (isDisabled && !finalTw.includes('disabled:')) {
        finalTw = prefixClasses(finalTw, 'disabled:');
      } else if (isFocus && !finalTw.includes('focus:')) {
        finalTw = prefixClasses(finalTw, 'focus:');
      }

      if (mediaPrefix) {
        finalTw = prefixClasses(finalTw, mediaPrefix);
      }

      // Flat key: strip leading dots
      let flatKey = rawSel.replace(/^\./, '').trim();
      if (mediaKey) {
        flatKey = `${flatKey}${mediaKey}`;
      }
      flat[flatKey] = finalTw;

      // Grouping logic for clean component architecture
      const baseMatch = rawSel.match(/^\.([a-zA-Z0-9_-]+)/);
      if (baseMatch) {
        const baseClass = baseMatch[1];
        if (!grouped[baseClass]) {
          grouped[baseClass] = {
            base: '',
            media: {},
            modifiers: {},
            combined: '',
          };
        }

        const group = grouped[baseClass];
        if (mediaPrefix) {
          const mKey = mediaPrefix.replace(':', '');
          group.media[mKey] = group.media[mKey] ? `${group.media[mKey]} ${finalTw}` : finalTw;
        } else if (rawSel === `.${baseClass}`) {
          group.base = finalTw;
        } else if (isHover) {
          group.hover = group.hover ? `${group.hover} ${finalTw}` : finalTw;
        } else if (isActive) {
          group.active = group.active ? `${group.active} ${finalTw}` : finalTw;
        } else if (isDisabled) {
          group.disabled = group.disabled ? `${group.disabled} ${finalTw}` : finalTw;
        } else if (isFocus) {
          group.focus = group.focus ? `${group.focus} ${finalTw}` : finalTw;
        } else {
          // Modifier like .status-badge.error
          const modKey = rawSel.replace(new RegExp(`^\\.${baseClass}\\.?`), '').trim();
          if (modKey) {
            group.modifiers[modKey] = finalTw;
          }
        }

        // Recompute combined
        const parts = [
          group.base,
          group.hover,
          group.active,
          group.focus,
          group.disabled,
          ...Object.values(group.modifiers),
          ...Object.values(group.media),
        ].filter(Boolean);
        group.combined = parts.join(' ').trim();
      }
    }
  });

  return { flat, grouped };
}
