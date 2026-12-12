import { createElement, type ReactNode, type Ref } from "react";
import { JB_HOST_TOKENS, type JbHostToken } from "./junebug-host";

export const JB_HOST_THEMES = ["light", "dark"] as const;

export type JbTheme = (typeof JB_HOST_THEMES)[number];

const plainFace = '"Inter", "Inter var", system-ui, -apple-system, "Segoe UI", sans-serif';

const sharedTokens: Record<JbHostToken, string> = {
  "--jb-host-accent": "#2f6b4f",
  "--jb-host-corner": "12px",
  "--jb-host-on-accent": "#ffffff",
  "--jb-host-on-surface": "#171d19",
  "--jb-host-outline": "#707973",
  "--jb-host-role-body": `400 16px/24px ${plainFace}`,
  "--jb-host-role-error-color": "#ba1a1a",
  "--jb-host-role-title": `650 44px/52px ${plainFace}`,
  "--jb-host-surface": "#ffffff",
};

const lightTokens: Record<JbHostToken, string> = sharedTokens;

const darkTokens: Record<JbHostToken, string> = {
  ...sharedTokens,
  "--jb-host-accent": "#8fd5b0",
  "--jb-host-on-accent": "#003824",
  "--jb-host-on-surface": "#dee4de",
  "--jb-host-outline": "#8a938c",
  "--jb-host-role-error-color": "#ffb4ab",
  "--jb-host-surface": "#131915",
};

const themeValues: Record<JbTheme, Record<JbHostToken, string>> = {
  light: lightTokens,
  dark: darkTokens,
};

const themeBlock = (theme: JbTheme): string => {
  const lines = [
    `  color-scheme: ${theme};`,
    ...JB_HOST_TOKENS.map((name) => `  ${name}: ${themeValues[theme][name]};`),
  ];
  return `[data-jb-theme="${theme}"] {\n${lines.join("\n")}\n}`;
};

const roleRules = [
  '[data-jb-role="body"] { font: var(--jb-host-role-body); }',
  '[data-jb-role="title"] { font: var(--jb-host-role-title); }',
  '[data-jb-role="error"] { font: var(--jb-host-role-body); color: var(--jb-host-role-error-color); }',
  "[data-jb-theme] { background: var(--jb-host-surface); color: var(--jb-host-on-surface); border-radius: var(--jb-host-corner); min-height: 100vh; padding: 24px; }",
  "[data-jb-theme] button { font: var(--jb-host-role-body); background: var(--jb-host-accent); color: var(--jb-host-on-accent); border: 1px solid var(--jb-host-outline); border-radius: var(--jb-host-corner); }",
  "[data-jb-theme] pre { font: var(--jb-host-role-body); white-space: pre-wrap; }",
  "[data-jb-theme] ul { list-style: none; padding: 0; }",
  "body { margin: 0; }",
].join("\n");

export const hostThemeCss = [...JB_HOST_THEMES.map((theme) => themeBlock(theme)), roleRules].join("\n");

const roleFontToken = {
  body: "--jb-host-role-body",
  title: "--jb-host-role-title",
} as const;

const roleTag = {
  body: "p",
  title: "h1",
} as const;

export type JbRole = keyof typeof roleFontToken;

const paintFont =
  (token: string): Ref<HTMLElement> =>
  (node) => {
    if (node === null) {
      return;
    }
    node.setAttribute("style", `font: var(${token})`);
  };

const paintError: Ref<HTMLElement> = (node) => {
  if (node === null) {
    return;
  }
  node.setAttribute("style", "font: var(--jb-host-role-body); color: var(--jb-host-role-error-color)");
};

export const HostTheme = ({ theme, children }: { readonly theme: JbTheme; readonly children?: ReactNode }) =>
  createElement("div", { "data-jb-theme": theme }, createElement("style", null, hostThemeCss), children);

export const HostRole = ({ role, children }: { readonly role: JbRole; readonly children?: ReactNode }) =>
  createElement(roleTag[role], { "data-jb-role": role, ref: paintFont(roleFontToken[role]) }, children);

export const HostError = ({ children }: { readonly children?: ReactNode }) =>
  createElement("p", { "data-jb-role": "error", ref: paintError }, children);
