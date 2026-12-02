import fs from "node:fs";
import path from "node:path";

const clientDir = path.join(process.cwd(), "build", "client");
if (!fs.existsSync(clientDir)) {
  throw new Error(`Missing build output at ${clientDir}`);
}

fs.writeFileSync(path.join(clientDir, ".nojekyll"), "", "utf8");
const indexHtml = path.join(clientDir, "index.html");
if (fs.existsSync(indexHtml)) {
  fs.copyFileSync(indexHtml, path.join(clientDir, "404.html"));
}

console.log(`Postbuild complete: ${clientDir}`);
