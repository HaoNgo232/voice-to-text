import { describe, it, expect } from 'vitest';
import { parseCssToDictionary } from '../../scripts/cssToTailwindDict';

describe('CSS to Tailwind Dictionary Generator', () => {
  it('translates simple class rule to tailwind utilities', () => {
    const css = `
      .card {
        display: flex;
        flex-direction: column;
        padding: 16px;
      }
    `;
    const dict = parseCssToDictionary(css);
    expect(dict.flat['card']).toBeDefined();
    expect(dict.flat['card']).toContain('flex');
    expect(dict.flat['card']).toContain('flex-col');
    expect(dict.flat['card']).toContain('p-[16px]');
  });

  it('handles CSS custom properties for colors and borders', () => {
    const css = `
      .badge {
        color: var(--pastel-green-text);
        background-color: var(--pastel-green-bg);
        border: 1px solid var(--pastel-green-border);
      }
    `;
    const dict = parseCssToDictionary(css);
    expect(dict.flat['badge']).toBeDefined();
    expect(dict.flat['badge']).toContain('text-[var(--pastel-green-text)]');
    expect(dict.flat['badge']).toContain('bg-[var(--pastel-green-bg)]');
    expect(dict.flat['badge']).toContain('border-[var(--pastel-green-border)]');
  });

  it('groups base class with modifiers and pseudo-states', () => {
    const css = `
      .btn-primary {
        background: #111111;
        color: #ffffff;
      }
      .btn-primary:hover {
        background: #333333;
      }
      .btn-primary:disabled {
        opacity: 0.6;
      }
    `;
    const dict = parseCssToDictionary(css);
    expect(dict.grouped['btn-primary']).toBeDefined();
    expect(dict.grouped['btn-primary'].base).toContain('bg-[#111111]');
    expect(dict.grouped['btn-primary'].hover).toContain('hover:bg-[#333333]');
    expect(dict.grouped['btn-primary'].disabled).toContain('disabled:opacity-60');
    expect(dict.grouped['btn-primary'].combined).toContain('hover:bg-[#333333]');
  });

  it('prefixes media queries appropriately', () => {
    const css = `
      @media (max-width: 1023px) {
        .workspace {
          padding: 20px;
        }
      }
    `;
    const dict = parseCssToDictionary(css);
    expect(dict.flat['workspace@max-lg']).toBeDefined();
    expect(dict.flat['workspace@max-lg']).toContain('max-lg:p-[20px]');
  });

  it('gracefully skips @keyframes without throwing', () => {
    const css = `
      @keyframes miniWave {
        0% { height: 4px; }
        100% { height: 16px; }
      }
      .wave-bar {
        width: 2px;
        height: 8px;
      }
    `;
    expect(() => parseCssToDictionary(css)).not.toThrow();
    const dict = parseCssToDictionary(css);
    expect(dict.flat['wave-bar']).toBeDefined();
    expect(dict.flat['wave-bar']).toContain('w-[2px]');
  });
});
