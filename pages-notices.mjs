import { readFile, writeFile } from 'node:fs/promises';

const notices = await Promise.all(
  ['desktop/FONT-LICENSE', 'node_modules/lucide/LICENSE'].map((path) => readFile(path, 'utf8')),
);
await writeFile('pages-dist/THIRD-PARTY-NOTICES.txt', notices.join('\n\n'));
