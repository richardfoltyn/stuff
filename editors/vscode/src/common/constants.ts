import * as path from "node:path";

export const STUFF_BINARY_NAME = process.platform === "win32" ? "stuff.exe" : "stuff";
export const BUNDLED_STUFF_EXECUTABLE = path.join("bundled", "libs", "bin", STUFF_BINARY_NAME);
export const DOCUMENT_SELECTOR = [{ language: "stata", scheme: "file", pattern: "**/*.{do,ado}" }];
