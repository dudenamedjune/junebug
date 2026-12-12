const { execFileSync } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");

const root = path.resolve(__dirname, "..");
const pkg = JSON.parse(fs.readFileSync(path.join(root, "package.json"), "utf8"));
const out = path.join(root, `junebug-${pkg.version}.vsix`);
const stage = fs.mkdtempSync(path.join(os.tmpdir(), "junebug-vsix-"));
const ext = path.join(stage, "extension");
fs.mkdirSync(ext, { recursive: true });

function copy(rel) {
  const from = path.join(root, rel);
  const to = path.join(ext, rel);
  fs.mkdirSync(path.dirname(to), { recursive: true });
  fs.cpSync(from, to, { recursive: true });
}

for (const rel of ["package.json", "README.md", "language-configuration.json", "dist", "syntaxes"]) {
  copy(rel);
}

const manifest = `<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011" xmlns:d="http://schemas.microsoft.com/developer/vsx-schema-design/2011">
  <Metadata>
    <Identity Language="en-US" Id="${pkg.name}" Version="${pkg.version}" Publisher="${pkg.publisher}"/>
    <DisplayName>${pkg.displayName}</DisplayName>
    <Description xml:space="preserve">${pkg.description}</Description>
    <Tags>junebug,language</Tags>
    <Categories>Programming Languages</Categories>
  </Metadata>
  <Installation>
    <InstallationTarget Id="Microsoft.VisualStudio.Code"/>
  </Installation>
  <Dependencies/>
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/>
  </Assets>
</PackageManifest>
`;
fs.writeFileSync(path.join(stage, "extension.vsixmanifest"), manifest);
fs.writeFileSync(
  path.join(stage, "[Content_Types].xml"),
  `<?xml version="1.0" encoding="utf-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension=".vsixmanifest" ContentType="text/xml"/>
  <Default Extension=".json" ContentType="application/json"/>
  <Default Extension=".js" ContentType="application/javascript"/>
  <Default Extension=".md" ContentType="text/markdown"/>
  <Default Extension=".txt" ContentType="text/plain"/>
</Types>
`
);

if (fs.existsSync(out)) fs.unlinkSync(out);
execFileSync("zip", ["-r", "-X", out, "extension.vsixmanifest", "[Content_Types].xml", "extension"], {
  cwd: stage,
  stdio: "inherit",
});
const stat = fs.statSync(out);
if (stat.size < 500) {
  throw new Error(`vsix is too small (${stat.size} bytes)`);
}
console.log(`wrote ${out} (${stat.size} bytes)`);
