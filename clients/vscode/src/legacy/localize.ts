import * as vscode from 'vscode';
import en from './lang/en.json';
import ja from './lang/ja.json';
import zhCn from './lang/zh-cn.json';

type Bundle = Record<string, string>;

const bundles: Record<string, Bundle> = { en, ja, 'zh-cn': zhCn };

let resolved: Bundle | undefined;

/**
 * Bundle for the display language: an exact match (`zh-cn`) or its base language (`en-us` -> `en`),
 * on top of the Japanese bundle, which is the most complete one.
 */
function bundle(): Bundle {
  if (resolved === undefined) {
    const language = vscode.env.language.toLowerCase();
    const own = bundles[language] ?? bundles[language.split('-')[0] ?? ''] ?? {};
    resolved = { ...ja, ...own };
  }
  return resolved;
}

/** Looks up a localized message, or `undefined` when no bundle has `key`. */
export function LocalizeUD(key: string): string | undefined {
  return bundle()[key];
}
