const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const vm = require('node:vm')

// 只隔离纯规则，不模拟应用运行；真实 UI 由 target 下的 CDP 脚本验证。
const source = fs.readFileSync(require.resolve('../dist/main.js'), 'utf8')
const start = source.indexOf('  var animationRules = {')
const end = source.indexOf('  function gestureDelay()', start)
assert.ok(start >= 0 && end > start, '找到动画规则定义')
const rules = vm.runInNewContext(source.slice(start, end) + ';animationRules')

test('久坐超过 1.5 倍提醒间隔才开始松懈', () => {
  const interval = 30 * 60000
  assert.equal(rules.slump(0, interval), '0')
  assert.equal(rules.slump(interval, interval), '0')
  assert.equal(rules.slump(interval * 1.5 - 1, interval), '0')
  assert.equal(rules.slump(interval * 1.5, interval), '1')
  assert.equal(rules.slump(interval * 2 - 1, interval), '1')
})

test('久坐下沉并周期性揉眼，不持续动作', () => {
  const interval = 30 * 60000
  assert.equal(rules.slump(interval * 2, interval), 'rub')
  assert.equal(rules.slump(interval * 2 + 3999, interval), 'rub')
  assert.equal(rules.slump(interval * 2 + 4000, interval), '2')
  assert.equal(rules.slump(interval * 2 + 44999, interval), '2')
  assert.equal(rules.slump(interval * 2 + 45000, interval), 'rub')
})

test('本地时间 19 点至次日 7 点使用夜间微调', () => {
  for (const hour of [19, 23, 0, 6]) assert.equal(rules.night(hour), true)
  for (const hour of [7, 12, 18]) assert.equal(rules.night(hour), false)
})

test('随机小动作间隔在 3–8 分钟且每次重新抽样', () => {
  assert.equal(rules.gestureDelay(() => 0), 180000)
  assert.equal(rules.gestureDelay(() => 0.5), 330000)
  assert.equal(rules.gestureDelay(() => 0.999999999), 480000)
  const values = [0.1, 0.8, 0.4].map(value => rules.gestureDelay(() => value))
  assert.equal(new Set(values).size, 3)
  for (const value of values) assert.ok(value >= 180000 && value <= 480000)
})
