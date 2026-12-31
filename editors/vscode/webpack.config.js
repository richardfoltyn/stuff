const fs = require("node:fs");
const path = require("node:path");

const logos = path.resolve(__dirname, "../../assets/logos");
fs.mkdirSync("bundled", { recursive: true });
fs.copyFileSync(path.join(logos, "stuff-logo-short-256x256.png"), "bundled/icon.png");
fs.copyFileSync(path.join(logos, "NOTICE.txt"), "bundled/LOGO-NOTICE.txt");

/** @type {import("webpack").Configuration} */
module.exports = {
  target: "node",
  entry: "./src/extension.ts",
  output: {
    path: path.resolve(__dirname, "dist"),
    filename: "extension.js",
    libraryTarget: "commonjs2",
  },
  externals: { vscode: "commonjs vscode" },
  resolve: { extensions: [".ts", ".js"] },
  module: {
    rules: [{ test: /\.ts$/, exclude: /node_modules/, use: "ts-loader" }],
  },
};
