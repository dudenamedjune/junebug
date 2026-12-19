import { join, sep } from "node:path";
import { API } from "typescript/unstable/sync";
import {
  NodeFlags,
  SyntaxKind,
  type CallExpression,
  type Node,
  type PropertyAccessExpression,
  type SourceFile,
  type VariableDeclarationList,
} from "typescript/unstable/ast";
import { cell, type Cell } from "./cell";

const FUNCTION_KIND: Readonly<Record<number, true>> = {
  [SyntaxKind.FunctionDeclaration]: true,
  [SyntaxKind.FunctionExpression]: true,
  [SyntaxKind.ArrowFunction]: true,
  [SyntaxKind.MethodDeclaration]: true,
  [SyntaxKind.Constructor]: true,
  [SyntaxKind.GetAccessor]: true,
  [SyntaxKind.SetAccessor]: true,
};

type Hits = Cell<readonly string[]>;

const isFunctionKind = (kind: SyntaxKind): boolean => FUNCTION_KIND[kind] === true;

const place = (node: Node): string => {
  const source = node.getSourceFile();
  const line = source.getLineAndCharacterOfPosition(node.getStart(source)).line + 1;
  return `${source.fileName}:${line}`;
};

const note = (hits: Hits, message: string): void => {
  hits.put([...hits.read(), message]);
};

const childInside = (node: Node, insideIf: boolean): boolean => {
  if (isFunctionKind(node.kind)) {
    return false;
  }
  if (node.kind === SyntaxKind.IfStatement) {
    return true;
  }
  return insideIf;
};

const noteNestedIf = (node: Node, insideIf: boolean, hits: Hits): void => {
  if (!insideIf) {
    return;
  }
  if (node.kind !== SyntaxKind.IfStatement) {
    return;
  }
  note(hits, `nested if ${place(node)}`);
};

const noteRebind = (node: Node, hits: Hits): void => {
  if (node.kind !== SyntaxKind.VariableDeclarationList) {
    return;
  }
  const list = node as VariableDeclarationList;
  if ((list.flags & NodeFlags.Let) === 0) {
    return;
  }
  note(hits, `rebind ${place(node)}`);
};

const calledName = (node: Node): string | null => {
  if (node.kind !== SyntaxKind.CallExpression) {
    return null;
  }
  const call = node as CallExpression;
  if (call.expression.kind !== SyntaxKind.PropertyAccessExpression) {
    return null;
  }
  const access = call.expression as PropertyAccessExpression;
  if (access.name.kind !== SyntaxKind.Identifier) {
    return null;
  }
  return access.name.text;
};

const noteCall = (node: Node, hits: Hits): void => {
  const name = calledName(node);
  if (name === "push") {
    note(hits, `push call ${place(node)}`);
    return;
  }
  if (name === "sort") {
    note(hits, `sort call ${place(node)}`);
  }
};

const visit = (node: Node, insideIf: boolean, hits: Hits): void => {
  noteNestedIf(node, insideIf, hits);
  noteRebind(node, hits);
  noteCall(node, hits);
  const next = childInside(node, insideIf);
  node.forEachChild((child) => {
    visit(child, next, hits);
    return undefined;
  });
};

const walkFile = (source: SourceFile): readonly string[] => {
  const hits = cell<readonly string[]>([]);
  visit(source, false, hits);
  return hits.read();
};

const projectHits = (api: API, configPath: string, srcDir: string): readonly string[] => {
  const snapshot = api.updateSnapshot({ openProjects: [configPath] });
  const project = snapshot.getProject(configPath);
  if (project === undefined) {
    throw new Error("missing project");
  }
  return project.program
    .getSourceFileNames()
    .filter((name) => name.startsWith(srcDir))
    .flatMap((name) => {
      const source = project.program.getSourceFile(name);
      if (source === undefined) {
        return [];
      }
      return walkFile(source);
    });
};

export const sourceHits = (siteRoot: string): readonly string[] => {
  const api = new API();
  try {
    return projectHits(api, join(siteRoot, "tsconfig.json"), `${join(siteRoot, "src")}${sep}`);
  } finally {
    api.close();
  }
};

export const sourceNames = (siteRoot: string): readonly string[] => {
  const api = new API();
  try {
    const configPath = join(siteRoot, "tsconfig.json");
    const srcDir = `${join(siteRoot, "src")}${sep}`;
    const snapshot = api.updateSnapshot({ openProjects: [configPath] });
    const project = snapshot.getProject(configPath);
    if (project === undefined) {
      throw new Error("missing project");
    }
    return project.program.getSourceFileNames().filter((name) => name.startsWith(srcDir));
  } finally {
    api.close();
  }
};

export const fileHits = (file: string): readonly string[] => {
  const api = new API();
  try {
    const snapshot = api.updateSnapshot({ openFiles: [file] });
    const project = snapshot.getDefaultProjectForFile(file);
    if (project === undefined) {
      throw new Error("missing project");
    }
    const source = project.program.getSourceFile(file);
    if (source === undefined) {
      throw new Error("missing source");
    }
    return walkFile(source);
  } finally {
    api.close();
  }
};
