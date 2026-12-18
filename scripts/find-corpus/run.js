// Runs every case of cases.js through VS Code's find and replace, and writes the cases and what
// happened to `XS_CORPUS`. VS Code loads this with --extensionTestsPath and closes when `run`
// returns. `record.ps1` starts it.
const fs = require('fs');
const path = require('path');
const vscode = require('vscode');
const { texts, cases } = require('./cases');

/** A UTF-16 column of `line` as a column in code points, as xscode counts. */
function column(line, utf16) {
  return Array.from(line.slice(0, utf16 - 1)).length + 1;
}

function range(document, selection) {
  const at = (position) => [
    position.line + 1,
    column(document.lineAt(position.line).text, position.character + 1),
  ];
  return [...at(selection.start), ...at(selection.end)];
}

function selections(editor) {
  return editor.selections.map((s) => range(editor.document, s));
}

/** A range in code point columns, as a VS Code selection. */
function toSelection(document, r) {
  const utf16 = (line, col) => {
    const text = document.lineAt(line - 1).text;
    return Array.from(text).slice(0, col - 1).join('').length;
  };
  return new vscode.Selection(r[0] - 1, utf16(r[0], r[1]), r[2] - 1, utf16(r[2], r[3]));
}

async function run(command, args) {
  await vscode.commands.executeCommand(command, args);
}

async function oneCase(text, c) {
  const document = await vscode.workspace.openTextDocument({ content: text, language: 'plaintext' });
  const editor = await vscode.window.showTextDocument(document);
  const start = c.selection ? toSelection(document, c.selection) : new vscode.Selection(0, 0, 0, 0);
  editor.selections = [start];
  const args = {
    searchString: c.search,
    replaceString: c.replace ?? '',
    isRegex: !!c.regex,
    matchWholeWord: !!c.wholeWord,
    isCaseSensitive: !!c.matchCase,
    preserveCase: !!c.preserveCase,
    findInSelection: !!c.inSelection,
  };
  const result = {};
  await run('editor.actions.findWithArgs', args);
  await run('editor.action.selectAllMatches');
  result.matches = selections(editor);

  editor.selections = [start];
  await run('editor.actions.findWithArgs', args);
  result.next = [];
  for (let i = 0; i < 4; i++) {
    await run('editor.action.nextMatchFindAction');
    result.next.push(selections(editor)[0]);
  }
  editor.selections = [start];
  await run('editor.actions.findWithArgs', args);
  result.previous = [];
  for (let i = 0; i < 4; i++) {
    await run('editor.action.previousMatchFindAction');
    result.previous.push(selections(editor)[0]);
  }

  editor.selections = [start];
  await run('editor.actions.findWithArgs', args);
  await run('editor.action.replaceAll');
  result.replaced = document.getText();
  result.eol = document.eol === vscode.EndOfLine.CRLF ? 'crlf' : 'lf';
  await run('closeFindWidget');
  await run('workbench.action.revertAndCloseActiveEditor');
  return result;
}

/** JSON with one case on each line, so that a change shows as a line in a diff. */
function write(file, head, items) {
  const lines = ['{'];
  for (const [key, value] of Object.entries(head)) {
    lines.push(` ${JSON.stringify(key)}: ${JSON.stringify(value)},`);
  }
  lines.push(' "cases": [');
  items.forEach((item, i) => {
    lines.push(`  ${JSON.stringify(item)}${i < items.length - 1 ? ',' : ''}`);
  });
  lines.push(' ]', '}', '');
  fs.writeFileSync(file, lines.join('\n'));
}

exports.run = async function () {
  const dir = process.env.XS_CORPUS;
  const results = [];
  for (const c of cases) {
    try {
      results.push(await oneCase(texts[c.text], c));
    } catch (error) {
      results.push({ error: String(error) });
    }
  }
  write(path.join(dir, 'find-cases.json'), { texts }, cases);
  write(path.join(dir, 'find-vscode.json'), { vscode: vscode.version }, results);
};
