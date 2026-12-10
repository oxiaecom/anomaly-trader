// Compare Rust tokens rather than line counts so formatting, comments, test
// renames and moving an unchanged test do not satisfy the requirement.
const rustToken = /\s+|\/\/[^\n]*|\/\*|(?:br|cr|r)(#*)"[^]*?"\1|(?:b|c)?"(?:\\[^]|[^"\\])*"|b?'(?:\\(?:u\{[\da-fA-F_]+\}|x[\da-fA-F]{2}|[^])|[^'\\\n])'|[\p{ID_Continue}]+|[^]/uy

function tokenize(source) {
  const tokens = []
  let offset = 0
  while (offset < source.length) {
    rustToken.lastIndex = offset
    const token = rustToken.exec(source)[0]
    offset = rustToken.lastIndex
    if (token === '/*') {
      let depth = 1
      while (depth > 0) {
        const boundary = /\/\*|\*\//g
        boundary.lastIndex = offset
        const match = boundary.exec(source)
        if (!match) throw new Error('Unterminated Rust block comment.')
        depth += match[0] === '/*' ? 1 : -1
        offset = boundary.lastIndex
      }
    } else if (!/^\s|^\/\//u.test(token)) {
      tokens.push(token)
    }
  }
  return tokens
}

const recognizedTests = new Set(['test', 'laravel::test', 'tokio::test'])

function closingToken(tokens, start) {
  const pairs = { '(': ')', '[': ']', '{': '}' }
  const stack = [pairs[tokens[start]]]
  for (let index = start + 1; index < tokens.length; index += 1) {
    const token = tokens[index]
    if (Object.hasOwn(pairs, token)) stack.push(pairs[token])
    if (token === stack.at(-1)) {
      stack.pop()
      if (!stack.length) return index
    }
  }
  throw new Error('Could not match delimiters in Rust source.')
}

function inspectRust(source) {
  const tokens = tokenize(source)
  const code = []
  const tests = []
  for (let index = 0; index < tokens.length;) {
    const start = index
    let test = false
    while (tokens[index] === '#' && tokens[index + 1] === '[') {
      const end = closingToken(tokens, index + 1)
      const attribute = tokens.slice(index + 2, end).join('')
      test ||= recognizedTests.has(attribute.split('(', 1)[0])
      index = end + 1
    }
    if (test) {
      let cursor = index
      while (['pub', 'async', 'unsafe', 'const'].includes(tokens[cursor])) {
        if (tokens[cursor++] === 'pub' && tokens[cursor] === '(') {
          cursor = closingToken(tokens, cursor) + 1
        }
      }
      if (tokens[cursor] === 'fn' && tokens[cursor + 2] === '(') {
        cursor = closingToken(tokens, cursor + 2) + 1
        while (cursor < tokens.length && !['{', ';', '}'].includes(tokens[cursor])) {
          cursor += ['(', '['].includes(tokens[cursor])
            ? closingToken(tokens, cursor) - cursor + 1 : 1
        }
        if (tokens[cursor] === '{') {
          const end = closingToken(tokens, cursor)
          if (end > cursor + 1) tests.push(JSON.stringify(tokens.slice(cursor + 1, end)))
          index = end + 1
          continue
        }
      }
    }
    if (index === start) index += 1
    code.push(...tokens.slice(start, index))
  }
  return { code: JSON.stringify(code), tests }
}

function testPolicy(changes) {
  let productionChanged = false
  const oldTests = new Map()
  const newTests = []
  for (const { oldPath, newPath, before, after } of changes) {
    const oldRust = oldPath?.endsWith('.rs')
    const newRust = newPath?.endsWith('.rs')
    const oldSource = inspectRust(oldRust ? before : '')
    const newSource = inspectRust(newRust ? after : '')
    const oldProduction = oldRust && !oldPath.startsWith('tests/')
    const newProduction = newRust && !newPath.startsWith('tests/')
    productionChanged ||= (oldProduction || newProduction)
      && (oldPath !== newPath || oldSource.code !== newSource.code)
    for (const body of oldSource.tests) oldTests.set(body, (oldTests.get(body) ?? 0) + 1)
    newTests.push(...newSource.tests)
  }

  const changedTest = newTests.some((body) => {
    const remaining = oldTests.get(body) ?? 0
    if (remaining === 0) return true
    oldTests.set(body, remaining - 1)
    return false
  })
  return !productionChanged || changedTest
}

module.exports = { testPolicy }
