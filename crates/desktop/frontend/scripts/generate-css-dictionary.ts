#!/usr/bin/env bun
import fs from 'fs';
import path from 'path';
import { parseCssToDictionary, type CssDictionary } from './cssToTailwindDict';

function generateMarkdownReference(dict: CssDictionary, sourceFile: string): string {
  const lines: string[] = [
    `# CSS to Tailwind Reference Cheat-Sheet`,
    ``,
    `> Auto-generated from \`${sourceFile}\` on ${new Date().toISOString().split('T')[0]}.`,
    `> Use this dictionary to replace legacy CSS class names with standard Tailwind utility classes in your components.`,
    ``,
    `## Component Groups`,
    ``,
    `| Component Class | Base Tailwind Utilities | Modifiers / States |`,
    `| :--- | :--- | :--- |`,
  ];

  for (const [name, group] of Object.entries(dict.grouped)) {
    const states: string[] = [];
    if (group.hover) states.push(`**hover**: \`${group.hover}\``);
    if (group.active) states.push(`**active**: \`${group.active}\``);
    if (group.focus) states.push(`**focus**: \`${group.focus}\``);
    if (group.disabled) states.push(`**disabled**: \`${group.disabled}\``);
    for (const [mod, tw] of Object.entries(group.modifiers)) {
      states.push(`**.${mod}**: \`${tw}\``);
    }
    const stateStr = states.length > 0 ? states.join('<br>') : '_None_';
    lines.push(`| \`.${name}\` | \`${group.base || '(only states)'}\` | ${stateStr} |`);
  }

  lines.push(``);
  lines.push(`## Flat Class Lookup (All Rules)`);
  lines.push(``);
  lines.push(`| Selector | Tailwind Utility String |`);
  lines.push(`| :--- | :--- |`);

  for (const [sel, tw] of Object.entries(dict.flat)) {
    lines.push(`| \`${sel}\` | \`${tw}\` |`);
  }

  lines.push(``);
  return lines.join('\n');
}

function main() {
  const args = process.argv.slice(2);
  const rootDir = path.resolve(__dirname, '..');
  const defaultSource = path.resolve(rootDir, 'src/styles/dashboard.css');
  const sourcePath = args[0] ? path.resolve(process.cwd(), args[0]) : defaultSource;

  if (!fs.existsSync(sourcePath)) {
    console.error(`[Error] CSS source file not found: ${sourcePath}`);
    process.exit(1);
  }

  console.log(`[css-to-tw] Parsing ${path.relative(rootDir, sourcePath)}...`);
  const cssContent = fs.readFileSync(sourcePath, 'utf-8');
  const dict = parseCssToDictionary(cssContent);

  const jsonOutputPath = args[1]
    ? path.resolve(process.cwd(), args[1])
    : path.resolve(rootDir, 'src/styles/css-tailwind-dict.json');
  const mdOutputPath = jsonOutputPath.replace(/\.json$/, '.md');

  fs.writeFileSync(jsonOutputPath, JSON.stringify(dict, null, 2), 'utf-8');
  fs.writeFileSync(mdOutputPath, generateMarkdownReference(dict, path.basename(sourcePath)), 'utf-8');

  const flatCount = Object.keys(dict.flat).length;
  const groupCount = Object.keys(dict.grouped).length;

  console.log(`[css-to-tw] Successfully processed ${path.basename(sourcePath)}:`);
  console.log(`  - ${groupCount} component groups`);
  console.log(`  - ${flatCount} flat selector mappings`);
  console.log(`  - Wrote JSON: ${path.relative(rootDir, jsonOutputPath)}`);
  console.log(`  - Wrote Markdown: ${path.relative(rootDir, mdOutputPath)}`);
}

main();
