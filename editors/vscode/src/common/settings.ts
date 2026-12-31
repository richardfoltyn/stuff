import * as vscode from "vscode";

export interface ISettings {
  enable: boolean;
  fixAll: boolean;
  path: string[];
  importStrategy: "fromEnvironment" | "useBundled";
}

export function getWorkspaceSettings(): ISettings {
  const config = vscode.workspace.getConfiguration("stuff");
  return {
    enable: config.get("enable", true),
    fixAll: config.get("fixAll", true),
    path: config.get("path", []),
    importStrategy: config.get("importStrategy", "fromEnvironment"),
  };
}
