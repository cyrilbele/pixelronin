// Run with Bun and the WDoc monorepo used by the reference validator.
import {resolve, join} from 'node:path';
import {pathToFileURL} from 'node:url';
if(process.argv.length<4)throw Error('Usage: bun scripts/check-wdoc.mjs /path/to/wdoc/monorepo game.wdoc [...]');
const url=pathToFileURL(join(resolve(process.argv[2]),'validator.wdoc.info/src/app/validation/validate-document.ts'));
const {validateDocument}=await import(url.href);
for(const name of process.argv.slice(3)){
  const report=await validateDocument(await Bun.file(name).arrayBuffer());
  console.log(JSON.stringify({file:name,format:report.format,verdict:report.verdict,checks:report.checks.filter(c=>c.level==='error')}));
  if(report.format!=='valid'||report.verdict!=='valid')process.exitCode=1;
}
