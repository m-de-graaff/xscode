// The texts of the find corpus, and the searches to run on each.

const code = [
  '// my cool header',
  '#include "cool.h"',
  '#include <iostream>',
  '',
  'int main() {',
  '    cout << "hello world, Hello!" << endl;',
  '    cout << "hello world again" << endl;',
  '    cout << "Hello world again" << endl;',
  '    cout << "helloworld again" << endl;',
  '}',
  '// blablablaciao',
  '',
].join('\n');

const texts = {
  code,
  'code-crlf': code.replace(/\n/g, '\r\n'),
  unicode:
    'Straße STRASSE strasse\nİstanbul istanbul ISTANBUL\nΣίσυφος σίσυφος ΣΊΣΥΦΟΣ\n😀 smile 😀smile😀 a😀b\ncafé CAFÉ cafe\u0301\n\ttab\u00a0nbsp\n',
  words: 'foo foo_bar foo-bar foo.bar Foo FOO\n$foo @foo #foo foo$\nfoofoo foo\tfoo\nfoo',
  blank: '\n\na\n\nb  \n\n',
  case: 'hello Hello HELLO hello-world Hello_World HeLLo\nhello-there Hello-There HELLO_THERE\n',
  'one-line': 'abc abc',
};

const literal = [
  { search: 'o', replace: '0' },
  { search: 'O', replace: '0', matchCase: true },
  { search: 'foo', replace: 'bar', wholeWord: true },
  { search: 'hello', replace: 'bye', wholeWord: true },
  { search: 'hello', replace: 'goodbye', preserveCase: true },
  { search: 'hello-world', replace: 'goodbye-moon', preserveCase: true },
  { search: 'hello_world', replace: 'goodbye_moon', preserveCase: true },
  { search: 'ß', replace: 'ss' },
  { search: 'STRASSE', replace: 'x' },
  { search: 'σ', replace: 's' },
  { search: 'ς', replace: 's' },
  { search: 'İ', replace: 'I' },
  { search: 'i', replace: '1' },
  { search: '😀', replace: ':)' },
  { search: 'é', replace: 'e' },
  { search: 'a\nb', replace: '-' },
  { search: '\n', replace: ' ' },
  { search: '  ', replace: ' ' },
  { search: '$', replace: 'S' },
  { search: 'abc', replace: 'abcabc' },
  { search: 'bla', replace: '$&' },
];

const regex = [
  { search: '^', replace: '> ' },
  { search: '$', replace: ';' },
  { search: '^$', replace: '-' },
  { search: '.*', replace: '[$&]' },
  { search: 'a*', replace: '_' },
  { search: '\\w+', replace: '\\u$&' },
  { search: '\\w+', replace: '\\U$&', matchCase: true },
  { search: '\\b', replace: '|' },
  { search: '(?<=f)o+', replace: '0' },
  { search: '\\p{Lu}', replace: '\\l$&', matchCase: true },
  { search: '[^\\x00-\\x7F]', replace: '?' },
  { search: '\\n', replace: '\\n\\n' },
  { search: '\\s+$', replace: '' },
  { search: 'o\\n', replace: '0\\n' },
  { search: '(\\w)\\1', replace: '$1' },
  { search: '\\r', replace: 'R' },
  { search: '\\r?\\n', replace: '|' },
  { search: '\\W+', replace: ' ' },
  { search: '[a-z]+\\n[a-z]', replace: '$&' },
  { search: '(?<first>\\w+) \\k<first>', replace: '$1' },
  { search: '(hel)(lo)?', replace: '$2$1$10$$' },
  { search: 'h.llo', replace: '\\L$&', wholeWord: true },
  { search: 'o(?=\\w)', replace: '0' },
  { search: '.', replace: 'x', matchCase: true },
  { search: '^.', replace: '\\u$&' },
  { search: '\\d+|ab', replace: '#' },
  { search: '[', replace: 'x' },
  { search: '😀|é', replace: '*' },
  { search: '(?:)', replace: '.' },
];

const cases = [];
for (const text of Object.keys(texts)) {
  for (const c of literal) cases.push({ text, ...c });
  for (const c of regex) cases.push({ text, regex: true, ...c });
}
// Find in Selection.
for (const selection of [[6, 1, 8, 1], [6, 5, 7, 20], [2, 2, 2, 9], [1, 1, 12, 1]]) {
  for (const c of [
    { search: 'hello', replace: 'X' },
    { search: '^', replace: '#', regex: true },
    { search: 'o', replace: '0', wholeWord: false },
  ]) {
    cases.push({ text: 'code', selection, inSelection: true, ...c });
  }
}
// A selection to start from, without Find in Selection.
for (const selection of [[7, 14, 7, 19], [6, 20, 6, 20], [12, 1, 12, 1]]) {
  cases.push({ text: 'code', selection, search: 'hello', replace: 'X' });
  cases.push({ text: 'code', selection, search: '^', replace: '', regex: true });
}

module.exports = { texts, cases };
