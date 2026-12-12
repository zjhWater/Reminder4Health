// Reminder4Health desktop widget: pixel workstation ported from the DSH plugin.
// Rust owns every timing/state decision; this file only renders snapshots
// from `get_state` / `state-changed` and maps clicks to invoke commands.
(function () {
  'use strict'

  var core = window.__TAURI__.core
  var eventApi = window.__TAURI__.event
  var appWindow = window.__TAURI__.window.getCurrentWindow()
  var invoke = core.invoke
  var listen = eventApi.listen

  var CUP_MS = 60 * 60 * 1000
  var GROW_MS = 5 * 60 * 1000
  var AUTO_HIDE_MS = 60 * 1000
  var MINI_HEIGHT = 64

  var TEXT = {
    zh: {
      tagSettings: '设置',
      close: '关闭',
      lang: '语言',
      langAuto: '跟随系统',
      statWork: '今日工作',
      interval: '提醒间隔',
      unitMinute: '分钟',
      sound: '提示音',
      volume: '提示音量',
      waterOn: '喝水提醒',
      unitCup: '杯',
      workRecord: '工作记录',
      workRecordAuto: '累计开机且在座的时长',
      autoStart: '开机自启',
      size: '画面大小',
      fontSize: '角标字号',
      bgOpacity: '背景透明度',
      smartAway: '智能休息',
      smartAwayHint: '空闲后自动离座，新输入自动回来；锁屏期间不计时',
      awayIdle: '空闲阈值',
      closeAction: '× 按钮',
      fullscreenDnd: '全屏时勿扰',
      fullscreenHint: '全屏时不弹卡片、不发通知、不响提示音；退出全屏后各补一次提醒',
      closeHide: '隐藏到托盘',
      closeQuit: '退出程序',
      resume: '恢复提醒',
      guide: '参考《中国居民膳食指南（2022）》：成年男性每天饮水 1700ml、女性 1500ml。',
      cardTitle: '站起来活动活动，喝点水',
      ack: '我站起来了！',
      snooze: '再过 5 分钟',
      pauseToday: '不再提醒',
      cupTitle: '已经专注一小时，去喝杯水吧',
      drank: '已喝一杯',
      gotIt: '知道了',
      miniCollapse: '收起到小杯排',
      settings: '设置',
      petLabel: '久坐提醒',
      pcLabel: '开机关机',
      chairLabel: '回来工作',
      cupLabel: '喝一杯',
      miniExpand: '展开挂件',
      badgeWork: '工作',
      badgeLeave: '离开',
      badgeOff: '收工',
      titleAway: '离开中 · 点椅子回来',
      titleOffWork: '今天已收工 · 点电脑重新开机',
      titleOff: '点一下显示器开始今天的工作',
      titlePaused: '今天不再提醒 · 收工或跨天后恢复',
      titleNext: function (c) { return '下次提醒 ' + c + ' · 点小人离开，点电脑关机' },
      titleIdle: '点小人离开 · 点电脑关机',
      hintAway: '已离开电脑，点椅子回来继续工作',
      hintOffWork: '今天已收工，点电脑可以重新开机',
      hintOff: '点一下画面里的显示器，开始今天的工作',
      hintPaused: '已暂停到今天结束，可点「恢复提醒」提前恢复',
      hintNext: function (c) { return '下次提醒 ' + c },
      titleWater: function (d, g) { return ' · 水 ' + d + '/' + g + ' 杯' },
      durHM: function (h, m) { return h + ' 小时 ' + m + ' 分' },
      durMin: function (m) { return m + ' 分钟' },
      cupN: function (i) { return '第 ' + i + ' 杯水' }
    },
    en: {
      tagSettings: 'Settings',
      close: 'Close',
      lang: 'Language',
      langAuto: 'Follow system',
      statWork: 'Worked',
      interval: 'Remind every',
      unitMinute: 'min',
      sound: 'Sound',
      volume: 'Volume',
      waterOn: 'Water',
      unitCup: 'cups',
      workRecord: 'Work log',
      workRecordAuto: 'desk time since boot',
      autoStart: 'Launch at login',
      size: 'Size',
      fontSize: 'Badge size',
      bgOpacity: 'Background opacity',
      smartAway: 'Smart away',
      smartAwayHint: 'Away after idle, back on new input; no timing while locked',
      awayIdle: 'Idle threshold',
      closeAction: '× button',
      fullscreenDnd: 'Do not disturb in fullscreen',
      fullscreenHint: 'No cards, notifications or chimes in fullscreen; each reminder is shown once after leaving fullscreen',
      closeHide: 'Hide to tray',
      closeQuit: 'Quit app',
      resume: 'Resume',
      guide: 'Reference: Chinese Dietary Guidelines (2022) — 1700 ml a day for adult men, 1500 ml for adult women.',
      cardTitle: 'Time to stand up and drink some water',
      ack: 'I stood up!',
      snooze: 'In 5 minutes',
      pauseToday: 'Not today',
      cupTitle: 'One hour focused — time for a glass of water',
      drank: 'I drank a cup',
      gotIt: 'Got it',
      miniCollapse: 'Collapse to cups',
      settings: 'Settings',
      petLabel: 'Stand-up reminder',
      pcLabel: 'Power',
      chairLabel: 'Back to work',
      cupLabel: 'Drink a cup',
      miniExpand: 'Expand widget',
      badgeWork: 'Working',
      badgeLeave: 'Away',
      badgeOff: 'Off',
      titleAway: 'Away — click the chair to come back',
      titleOffWork: 'Done for today — click the monitor to start again',
      titleOff: 'Click the monitor to start your day',
      titlePaused: 'No reminders today · resumes after shutdown or tomorrow',
      titleNext: function (c) { return 'Next reminder ' + c + ' · click the worker to leave, the monitor to shut down' },
      titleIdle: 'Click the worker to leave · click the monitor to shut down',
      hintAway: 'Away from the desk — click the chair to come back',
      hintOffWork: 'Done for today — click the monitor to start again',
      hintOff: 'Click the monitor in the scene to start your day',
      hintPaused: 'Paused until end of day — Resume restores it earlier',
      hintNext: function (c) { return 'Next reminder ' + c },
      titleWater: function (d, g) { return ' · water ' + d + '/' + g },
      durHM: function (h, m) { return h + 'h ' + m + 'm' },
      durMin: function (m) { return m + ' min' },
      cupN: function (i) { return 'Cup ' + i }
    }
  }

  var TEMPLATE = [
    '<style>',
    ':host{all:initial;display:block;position:fixed;right:0;bottom:0;--scale:1;--ui:32px;--base:240px;--hsize:15px;',
    // 底板跟随系统主题：浅色白底、深色深灰底，透明度由 --bg-opacity 控制。
    '--bg-plate:rgba(245,246,248,var(--bg-opacity,.5));',
    'font-family:-apple-system,BlinkMacSystemFont,"Segoe UI","Microsoft YaHei",system-ui,sans-serif;',
    'font-size:15px;line-height:1.5;color:#1f2430;-webkit-font-smoothing:antialiased;-webkit-tap-highlight-color:transparent}',
    '.stack{position:relative;display:flex;flex-direction:column;align-items:flex-end;gap:8px;padding:8px;box-sizing:border-box}',
    '.stage{display:block;line-height:0;transform-origin:center bottom}',
    '[hidden]{display:none!important}',
    '.card,.panel{position:relative;width:340px;box-sizing:border-box;background:#fff;',
    'border:1px solid #e6e8f0;border-radius:14px;font-family:var(--hfont,inherit);font-size:var(--hsize,15px);',
    'line-height:1.6;box-shadow:0 10px 30px rgba(24,32,55,.14),0 2px 6px rgba(24,32,55,.06);padding:14px 16px 12px;overflow:auto;overflow-wrap:anywhere}',
    '.panel{position:fixed;right:8px;top:8px;z-index:4;max-height:calc(100vh - 16px);max-width:calc(100vw - 16px)}',
    '@keyframes cardIn{from{opacity:0;transform:translateY(8px) scale(.98)}to{opacity:1;transform:none}}',
    '.card.show{animation:cardIn .18s ease-out}',
    '.card-top{display:flex;align-items:center;justify-content:space-between;margin-bottom:6px}',
    '.tag{font-size:calc(var(--hsize,15px) * .86);letter-spacing:.08em;color:#7b8496;background:#f2f4f9;border-radius:6px;padding:2px 7px}',
    '.icon{border:0;background:transparent;color:#98a2b3;font-size:15px;line-height:1;cursor:pointer;padding:2px 5px;border-radius:6px}',
    '.icon:hover{background:#f2f4f9;color:#4b5563}',
    'h2{font-size:calc(var(--hsize,15px) * 1.2);margin:2px 0 4px;font-weight:600;letter-spacing:.02em}',
    'p{margin:0;color:#5b6478}',
    '.row{display:flex;gap:8px;margin-top:12px;flex-wrap:wrap}',
    '.row.actions{gap:7px;margin-top:14px;flex-wrap:wrap}',
    '.row.actions button{flex:1 1 110px;min-width:0;padding:9px 4px;font-size:calc(var(--hsize,15px) * .95);white-space:normal;overflow-wrap:anywhere}',
    'button{font:inherit;cursor:pointer;border-radius:9px;padding:8px 13px;border:1px solid transparent;',
    'transition:background .12s ease}',
    '.primary{background:#4f7fe0;color:#fff;font-weight:600}',
    '.primary:hover{background:#446fca}',
    '.ghost{background:#f5f7fb;color:#3d475b;border-color:#e3e7f0}',
    '.ghost:hover{background:#eceff7}',
    '.field{display:flex;align-items:center;gap:8px;margin:8px 0;color:#4b5563;font-size:calc(var(--hsize,15px) * .93)}',
    '.field>span{width:66px;flex:none;color:#7b8496}',
    ':host([lang="en"]) .field>span{width:88px}',
    ':host([lang="en"]) .field{font-size:calc(var(--hsize,15px) * .88)}',
    '.field b{color:#b6bdcb;font-weight:400}',
    '.field em{font-style:normal;color:#98a2b3;font-size:calc(var(--hsize,15px) * .86)}',
    '.field input[type=number]{width:60px}',
    '.field input[type=range]{width:100px;accent-color:#4f7fe0}',
    '.field input,.field select{padding:3px 6px;border:1px solid #e3e7f0;border-radius:7px;font:inherit;font-size:inherit;background:#fbfcfe;color:#1f2430}',
    '.field select{padding-right:2px;cursor:pointer}',
    '.field input[type=checkbox]{width:15px;height:15px;accent-color:#4f7fe0}',
    '.scaleval{width:42px;text-align:right;color:#98a2b3;font-variant-numeric:tabular-nums}',
    '.hint{margin-top:10px;font-size:calc(var(--hsize,15px) * .86);color:#98a2b3}',
    '.pet{position:relative;display:flex;flex-direction:column;align-items:center;gap:4px;margin:0;padding:4px 6px 2px;',
    'border:0;border-radius:12px;background:var(--bg-plate);cursor:grab;user-select:none;touch-action:none;',
    '-webkit-tap-highlight-color:transparent}',
    '.pet:active{cursor:grabbing}',
    '.pet:focus,.pet:focus-visible{outline:none}',
    '.menu{position:absolute;right:2px;top:4px;width:26px;height:26px;padding:0;border:0;border-radius:8px;',
    'background:#3d4b6d;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:3px;cursor:pointer;',
    'opacity:0;transform:translateY(4px);pointer-events:none;transition:opacity .14s ease,transform .14s ease;',
    'box-shadow:0 3px 10px rgba(24,32,55,.25);z-index:2}',
    '.menu span{display:block;width:12px;height:2px;border-radius:1px;background:#fff}',
    '.menu:hover{background:#4a5a80}',
    '.menu.close{right:62px;font-size:12px;line-height:26px;color:#fff;text-align:center;font-weight:400}',
    '.menu.close:hover{background:#b3423a}',
    '.menu:focus-visible{opacity:1;transform:none;pointer-events:auto}',
    ':host(:hover) .menu{opacity:1;transform:none;pointer-events:auto}',
    ':host([data-open]) .menu{opacity:0;pointer-events:none}',
    '.menu.mini{right:32px}',
    ':host([data-mini]) .pet,:host([data-mini]) .menu{display:none}',
    '.minibar{position:relative;display:flex;align-items:flex-end;gap:6px;padding:8px;box-sizing:border-box;pointer-events:auto;cursor:grab;',
    'user-select:none;-webkit-user-select:none}',
    '.minibar.dragging{cursor:grabbing}',
    '.minicup{pointer-events:auto;width:22px;height:26px;padding:0;border:0;background:none;cursor:pointer;',
    'transform-origin:50% 100%;transition:opacity .3s ease}',
    '.minicup svg{display:block;width:100%;height:100%;overflow:visible}',
    '.minicups{display:flex;align-items:flex-end;gap:6px}',
    '.minicup .mwater{fill:#4aa3e0;transform-box:fill-box;transform-origin:center bottom;transition:transform .6s linear}',
    '.minicup .mglass{fill:#e8f5fd;stroke:#b9c3d6;stroke-width:1.1}',
    '.minicup.empty .mglass{fill:#dde3ee;stroke:#c3cbdb}',
    '.minicup.empty .mwater{opacity:0}',
    '.minicup.done{opacity:.22}',
    '.minicup.full svg{animation:cupBreath 1.8s ease-in-out infinite}',
    '@keyframes cupBreath{0%,100%{transform:scale(1)}50%{transform:scale(1.04)}}',
    '.miniacts{display:flex;align-items:center;gap:4px;margin-left:2px;opacity:0;pointer-events:none;transition:opacity .12s ease}',
    '.minibar:hover .miniacts{opacity:1;pointer-events:auto}',
    '.miniico{width:26px;height:26px;padding:0;border:0;border-radius:8px;background:#3d4b6d;color:#fff;',
    'display:flex;flex-direction:column;align-items:center;justify-content:center;gap:3px;cursor:pointer}',
    '.miniico:hover{background:#33405c}',
    '.miniico span{display:block;width:12px;height:2px;border-radius:1px;background:#fff}',
    '.miniico.plus{font-size:16px;line-height:26px;display:block;text-align:center;font-weight:400}',
    '.chips{display:flex;align-items:baseline;justify-content:center;gap:7px}',
    '.drinkcount{font-variant-numeric:tabular-nums;min-width:1.1em;text-align:right;color:#4f7fe0;font-weight:600}',
    '.badge{font-size:var(--ui);line-height:1.3;letter-spacing:.04em;color:#5b6478;',
    'font-variant-numeric:tabular-nums}',
    '.stat{display:flex;justify-content:space-between;gap:10px;padding:8px 10px;margin-bottom:6px;border-radius:9px;',
    'background:#f6f8fc;color:#3d475b;font-size:calc(var(--hsize,15px) * .92)}',
    '.stat b{font-weight:600;font-variant-numeric:tabular-nums}',
    'svg.scene{width:calc(var(--base) * var(--scale));height:calc(var(--base) * 109 / 140 * var(--scale));display:block;image-rendering:pixelated;shape-rendering:crispEdges;overflow:hidden}',
    '.power path{shape-rendering:geometricPrecision}',
    '.hair{fill:#2b3142}.skin{fill:#f0b892}.shirt{fill:#4f7fe0}.pants{fill:#2f3648}.ink{fill:#1f2430}',
    '.chair{fill:#8b93a7}.wood{fill:#b07a45}.bezel{fill:#262b36}.screen{fill:#8fd8ff}.code{fill:#2f6f9e}',
    '.kb{fill:#cfd6e4}.cupbody{fill:#e8f5fd;stroke:#a9cfe5;stroke-width:.35}.cupwater{fill:#4aa3e0}.cupshine{fill:#fbfeff}.cuprim{fill:#c7e4f4}',
    '.power{display:none}',
    ':host([data-pc="off"]) .power{display:inline}',
    '.pose-stand,.pose-walk,.pose-legsup,.pose-sip{display:none}',
    '[tabindex]:focus{outline:none}',
    '.cupwater{transition:transform .8s linear,opacity .4s ease;transform-box:fill-box;transform-origin:center bottom}',
    '@keyframes sipPulse{0%{transform:none}35%{transform:translateY(-1px) scale(1.06)}100%{transform:none}}',
    '#cup.sip{animation:sipPulse .45s ease-out}',
    '.hit{cursor:pointer}',
    'svg:focus,svg *:focus{outline:none}',
    '.hit:hover{filter:brightness(1.08)}',
    ':host([data-pc="off"]) .screen{fill:#39415a}',
    ':host([data-pc="off"]) .code{display:none}',
    ':host([data-mode="stand"]) .pose-sit{display:none}',
    ':host([data-mode="stand"]) .pose-stand{display:inline}',
    ':host([data-mode="stand"]) .code{opacity:.12}',
    ':host([data-mode="leaving"]) .pose-sit,:host([data-mode="away"]) .pose-sit,:host([data-mode="returning"]) .pose-sit{display:none}',
    ':host([data-mode="off"]) .pose-sit,:host([data-mode="boot"]) .pose-sit,:host([data-mode="paused"]) .pose-sit{display:none}',
    ':host([data-mode="off"]) .pose-legsup,:host([data-mode="boot"]) .pose-legsup,:host([data-mode="paused"]) .pose-legsup{display:inline}',
    ':host([data-mode="sip"]) .pose-sit{display:none}',
    ':host([data-mode="sip"]) .pose-sip{display:inline}',
    ':host([data-mode="sip"]) #cup{opacity:0}',
    ':host([data-mode="leaving"]) .pose-walk,:host([data-mode="returning"]) .pose-walk{display:inline}',
    ':host([data-mode="leaving"]) .figure{animation:walkOut 1.15s steps(10,end) forwards}',
    ':host([data-mode="returning"]) .figure{animation:walkIn 1.15s steps(10,end) forwards}',
    ':host([data-mode="away"]) .pet{opacity:.6}',
    ':host([data-mode="off"]) .pet{opacity:.55}',
    '.bob{animation:bob 2.6s steps(1,end) infinite}',
    '@keyframes bob{0%,100%{transform:translateY(0)}50%{transform:translateY(1px)}}',
    '.hand-a{animation:blinkA .44s steps(1,end) infinite}',
    '.hand-b{animation:blinkB .44s steps(1,end) infinite}',
    '.leg-a{animation:blinkA .46s steps(1,end) infinite}',
    '.leg-b{animation:blinkB .46s steps(1,end) infinite}',
    '@keyframes blinkA{0%,49%{opacity:1}50%,100%{opacity:0}}',
    '@keyframes blinkB{0%,49%{opacity:0}50%,100%{opacity:1}}',
    '@keyframes walkOut{0%{transform:translateX(0);opacity:1}70%{opacity:1}100%{transform:translateX(-22px);opacity:0}}',
    '@keyframes walkIn{0%{transform:translateX(-22px);opacity:0}30%{opacity:1}100%{transform:none;opacity:1}}',
    '.code{animation:flick 3.2s steps(1,end) infinite}',
    '@keyframes flick{0%,100%{opacity:1}58%{opacity:.5}62%{opacity:1}}',
    '.pose-stand{animation:stretch 1.4s steps(1,end) infinite}',
    '@keyframes stretch{0%,100%{transform:translateY(0)}50%{transform:translateY(-1px)}}',
    '@media (prefers-reduced-motion:reduce){.bob,.hand-a,.hand-b,.leg-a,.leg-b,.code,.pose-stand,.figure,.card.show,#cup.sip,.minicup.full svg{animation:none!important}}',
    '@media (prefers-color-scheme:dark){:host{color:#e7eaf3;--bg-plate:rgba(26,29,38,var(--bg-opacity,.5))}.card,.panel{background:#1c2130;border-color:#2b3247}',
    '.tag{background:#252c3d;color:#98a2b3}.badge{color:#a9b2c7}.icon:hover{background:#252c3d}p{color:#a9b2c7}',
    '.ghost{background:#252c3d;border-color:#2f374b;color:#dfe5f2}.ghost:hover{background:#2c3549}',
    '.field input,.field select{background:#232a3a;border-color:#333b52;color:#e7eaf3}.hint{color:#7b8496}}',
    '</style>',
    '<div class="stack" id="stack">',
    '  <section class="panel" id="panel" hidden>',
    '    <div class="card-top"><span class="tag" data-i18n="tagSettings">设置</span><button class="icon" id="panelClose" title="关闭" data-i18n-title="close">✕</button></div>',
    '    <label class="field"><span data-i18n="lang">语言</span><select id="fLang"><option value="auto" data-i18n="langAuto">跟随系统</option><option value="zh">中文</option><option value="en">English</option></select></label>',
    '    <div class="stat" id="statWork"><span data-i18n="statWork">今日工作</span><b id="statWorkVal">0 分钟</b></div>',
    '    <label class="field"><span data-i18n="interval">提醒间隔</span><input id="fInterval" type="number" min="5" max="180" step="5"><em data-i18n="unitMinute">分钟</em></label>',
    '    <label class="field"><span data-i18n="sound">提示音</span><input id="fSound" type="checkbox"></label>',
    '    <label class="field"><span data-i18n="volume">提示音量</span><input id="fVolume" type="range" min="0" max="100" step="5"><em class="scaleval" id="fVolumeVal">70%</em></label>',
    '    <label class="field"><span data-i18n="waterOn">喝水提醒</span><input id="fWaterOn" type="checkbox"><b class="drinkcount" id="drinkCount">0</b><em>/</em><input id="fWaterGoal" type="number" min="1" max="20" step="1"><em data-i18n="unitCup">杯</em></label>',
    '    <label class="field"><span data-i18n="workRecord">工作记录</span><input id="fShowWork" type="checkbox"><em data-i18n="workRecordAuto">累计开机且在座的时长</em></label>',
    '    <label class="field"><span data-i18n="autoStart">开机自启</span><input id="fAutoStart" type="checkbox"></label>',
    '    <label class="field"><span data-i18n="bgOpacity">背景透明度</span><input id="fBgOpacity" type="range" min="0" max="100" step="1"><em class="scaleval" id="fBgOpacityVal">50%</em></label>',
    '    <label class="field"><span data-i18n="smartAway">智能休息</span><input id="fSmartAway" type="checkbox"></label>',
    '    <label class="field" id="idleField"><span data-i18n="awayIdle">空闲阈值</span><input id="fAwayIdle" type="number" min="1" max="10" step="1"><em data-i18n="unitMinute">分钟</em></label>',
    '    <p class="hint" data-i18n="smartAwayHint">空闲后自动离座，新输入自动回来；锁屏期间不计时</p>',
    '    <label class="field"><span data-i18n="fullscreenDnd">全屏时勿扰</span><input id="fFullscreenDnd" type="checkbox"></label>',
    '    <p class="hint" data-i18n="fullscreenHint">全屏时不弹卡片、不发通知、不响提示音；退出全屏后各补一次提醒</p>',
    '    <label class="field"><span data-i18n="closeAction">× 按钮</span><select id="fCloseAction"><option value="hide" data-i18n="closeHide">隐藏到托盘</option><option value="quit" data-i18n="closeQuit">退出程序</option></select></label>',
    '    <label class="field"><span data-i18n="size">画面大小</span><input id="fScale" type="range" min="50" max="300" step="5"><em class="scaleval" id="fScaleVal">100%</em></label>',
    '    <label class="field"><span data-i18n="fontSize">角标字号</span><input id="fFont" type="range" min="20" max="48" step="2"><em class="scaleval" id="fFontVal">32px</em></label>',
    '    <div class="row"><button class="ghost" id="resumeBtn" hidden data-i18n="resume">恢复提醒</button></div>',
    '    <p class="hint" id="hint"></p>',
    '  </section>',
    '  <section class="card" id="card" hidden>',
    '    <h2 data-i18n="cardTitle">站起来活动活动，喝点水</h2>',
    '    <div class="row actions"><button class="primary" id="ack" data-i18n="ack">我站起来了！</button><button class="ghost" id="snooze" data-i18n="snooze">再过 5 分钟</button>',
    '      <button class="ghost" id="pauseToday" data-i18n="pauseToday">不再提醒</button></div>',
    '  </section>',
    '  <section class="card" id="cupCard" hidden>',
    '    <h2 data-i18n="cupTitle">已经专注一小时，去喝杯水吧</h2>',
    '    <div class="row actions"><button class="primary" id="cupDrink" data-i18n="drank">已喝一杯</button><button class="ghost" id="cupGotIt" data-i18n="gotIt">知道了</button></div>',
    '  </section>',
    '  <button class="pet" id="pet" type="button" aria-label="久坐提醒" data-i18n-aria="petLabel">',
    '    <span class="stage">',
    '    <svg class="scene" viewBox="0 0 36 28" aria-hidden="true">',
    '      <rect class="wood" x="12" y="20" width="24" height="3"/>',
    '      <rect class="wood" x="13" y="23" width="1" height="4"/>',
    '      <rect class="wood" x="34" y="23" width="1" height="4"/>',
    '      <g class="hit" id="pc" role="button" tabindex="0" aria-label="开机关机" data-i18n-aria="pcLabel">',
    '        <rect class="bezel" x="24" y="7" width="11" height="9"/>',
    '        <rect class="screen" x="25" y="8" width="9" height="7"/>',
    '        <rect class="code" x="26" y="9" width="6" height="1"/>',
    '        <rect class="code" x="26" y="11" width="7" height="1"/>',
    '        <rect class="code" x="26" y="13" width="5" height="1"/>',
    '        <g class="power">',
    '          <path d="M29.5 9.2v2.4" stroke="#f05252" stroke-width="0.75" stroke-linecap="round"/>',
    '          <path d="M28 10.3A2.2 2.2 0 1 0 31 10.3" fill="none" stroke="#f05252" stroke-width="0.75" stroke-linecap="round"/>',
    '        </g>',
    '        <rect class="bezel" x="28" y="16" width="3" height="4"/>',
    '        <rect class="bezel" x="26" y="19" width="7" height="1"/>',
    '      </g>',
    '      <rect class="kb" x="12" y="19" width="4" height="1"/>',
    '      <g class="hit" id="chair" role="button" tabindex="0" aria-label="回来工作" data-i18n-aria="chairLabel">',
    '        <rect class="chair" x="1" y="9" width="4" height="2" rx="1"/>',
    '        <rect class="chair" x="1" y="11" width="3" height="9"/>',
    '        <rect class="chair" x="1" y="17" width="4" height="3"/>',
    '        <rect class="chair" x="1" y="20" width="8" height="2" rx="1"/>',
    '        <rect class="chair" x="8" y="17" width="2" height="4"/>',
    '        <rect class="chair" x="7" y="16" width="4" height="1" rx="1"/>',
    '        <rect class="chair" x="5" y="22" width="2" height="2"/>',
    '        <rect class="chair" x="2" y="24" width="8" height="1" rx="1"/>',
    '        <rect class="chair" x="2" y="25" width="2" height="1"/>',
    '        <rect class="chair" x="5" y="25" width="2" height="1"/>',
    '        <rect class="chair" x="8" y="25" width="2" height="1"/>',
    '      </g>',
    '      <g class="figure">',
    '        <g class="pose pose-sit">',
    '          <rect class="pants" x="6" y="20" width="6" height="2"/>',
    '          <rect class="pants" x="9" y="22" width="2" height="4"/>',
    '          <rect class="ink" x="8" y="26" width="4" height="1"/>',
    '          <rect class="shirt" x="6" y="13" width="6" height="7"/>',
    '          <rect class="shirt" x="11" y="14" width="2" height="3"/>',
    '          <rect class="shirt" x="13" y="17" width="3" height="1"/>',
    '          <rect class="skin hand-a" x="16" y="18" width="2" height="1"/>',
    '          <rect class="skin hand-b" x="18" y="18" width="1" height="1"/>',
    '          <g class="bob">',
    '            <rect class="skin" x="6" y="6" width="6" height="7"/>',
    '            <rect class="hair" x="6" y="6" width="6" height="2"/>',
    '            <rect class="ink" x="10" y="9" width="1" height="1"/>',
    '            <rect class="ink" x="9" y="11" width="2" height="1"/>',
    '          </g>',
    '        </g>',
    '        <g class="pose pose-sip">',
    '          <rect class="pants" x="6" y="20" width="6" height="2"/>',
    '          <rect class="pants" x="9" y="22" width="2" height="4"/>',
    '          <rect class="ink" x="8" y="26" width="4" height="1"/>',
    '          <rect class="shirt" x="6" y="13" width="6" height="7"/>',
    '          <rect class="shirt" x="12" y="14" width="2" height="3"/>',
    '          <rect class="shirt" x="12" y="11" width="2" height="3"/>',
    '          <rect class="skin" x="12" y="10" width="2" height="1"/>',
    '          <g class="bob">',
    '            <rect class="skin" x="6" y="6" width="6" height="7"/>',
    '            <rect class="hair" x="6" y="6" width="6" height="2"/>',
    '            <rect class="ink" x="10" y="9" width="1" height="1"/>',
    '            <rect class="ink" x="9" y="11" width="2" height="1"/>',
    '          </g>',
    '          <polygon class="cupbody" points="12.4,8.4 15.4,8.4 14.8,11.9 12.9,11.9"/>',
    '          <polygon class="cupwater" points="12.6,9.4 15.2,9.4 14.8,11.9 12.9,11.9"/>',
    '          <polygon class="cuprim" points="12.4,8.4 15.4,8.4 15.4,8.95 12.4,8.95"/>',
    '        </g>',
    '        <g class="pose pose-stand">',
    '          <rect class="pants" x="7" y="21" width="2" height="6"/>',
    '          <rect class="pants" x="11" y="21" width="2" height="6"/>',
    '          <rect class="ink" x="6" y="27" width="3" height="1"/>',
    '          <rect class="ink" x="11" y="27" width="3" height="1"/>',
    '          <rect class="shirt" x="6" y="13" width="6" height="8"/>',
    '          <rect class="skin" x="6" y="6" width="6" height="7"/>',
    '          <rect class="hair" x="6" y="6" width="6" height="2"/>',
    '          <rect class="ink" x="7" y="9" width="1" height="1"/>',
    '          <rect class="ink" x="10" y="9" width="1" height="1"/>',
    '          <rect class="ink" x="8" y="11" width="2" height="1"/>',
    '          <rect class="shirt" x="4" y="13" width="2" height="2"/>',
    '          <rect class="shirt" x="4" y="10" width="2" height="3"/>',
    '          <rect class="shirt" x="3" y="7" width="2" height="3"/>',
    '          <rect class="skin" x="3" y="4" width="2" height="3"/>',
    '          <rect class="shirt" x="12" y="13" width="2" height="2"/>',
    '          <rect class="shirt" x="12" y="10" width="2" height="3"/>',
    '          <rect class="shirt" x="13" y="7" width="2" height="3"/>',
    '          <rect class="skin" x="13" y="4" width="2" height="3"/>',
    '        </g>',
    '        <g class="pose pose-walk">',
    '          <rect class="pants" x="5" y="20" width="7" height="1"/>',
    '          <rect class="pants leg-a" x="5" y="21" width="2" height="4"/>',
    '          <rect class="ink leg-a" x="3" y="25" width="3" height="1"/>',
    '          <rect class="pants leg-b" x="11" y="21" width="2" height="4"/>',
    '          <rect class="ink leg-b" x="11" y="25" width="3" height="1"/>',
    '          <rect class="shirt" x="6" y="13" width="6" height="7"/>',
    '          <rect class="shirt" x="5" y="14" width="2" height="4"/>',
    '          <rect class="shirt" x="11" y="14" width="2" height="4"/>',
    '          <rect class="skin" x="6" y="6" width="6" height="7"/>',
    '          <rect class="hair" x="6" y="6" width="6" height="2"/>',
    '          <rect class="ink" x="8" y="9" width="1" height="1"/>',
    '          <rect class="ink" x="7" y="11" width="1" height="1"/>',
    '        </g>',
    '        <g class="pose pose-legsup">',
    '          <rect class="pants" x="8" y="18" width="5" height="3"/>',
    '          <rect class="pants" x="12" y="17" width="4" height="3"/>',
    '          <rect class="ink" x="14" y="16" width="2" height="2"/>',
    '          <rect class="ink" x="15" y="19" width="2" height="2"/>',
    '          <rect class="shirt" x="5" y="13" width="6" height="7"/>',
    '          <rect class="shirt" x="4" y="14" width="2" height="4"/>',
    '          <rect class="skin" x="4" y="18" width="2" height="1"/>',
    '          <rect class="shirt" x="11" y="14" width="2" height="4"/>',
    '          <rect class="skin" x="11" y="18" width="2" height="1"/>',
    '          <g class="bob">',
    '            <rect class="skin" x="4" y="6" width="6" height="7"/>',
    '            <rect class="hair" x="4" y="6" width="6" height="2"/>',
    '            <rect class="ink" x="8" y="9" width="1" height="1"/>',
    '            <rect class="ink" x="7" y="11" width="2" height="1"/>',
    '          </g>',
    '        </g>',
    '      </g>',
    '      <g class="hit" id="cup" role="button" tabindex="0" aria-label="喝一杯" data-i18n-aria="cupLabel">',
    '        <clipPath id="cupGlass"><polygon points="17.6,13.6 21.6,13.6 20.8,20 18.4,20"/></clipPath>',
    '        <polygon class="cupbody" points="17.6,13.6 21.6,13.6 20.8,20 18.4,20"/>',
    '        <g clip-path="url(#cupGlass)">',
    '          <rect class="cupwater" id="cupWater" x="17.6" y="13.6" width="4" height="6.4"/>',
    '        </g>',
    '        <polygon class="cupshine" points="18.3,14.1 18.9,14.1 18.7,19.4 18.2,19.4"/>',
    '        <polygon class="cuprim" points="17.6,13.6 21.6,13.6 21.6,14.2 17.6,14.2"/>',
    '      </g>',
    '    </svg>',
    '    </span>',
    '    <span class="chips">',
    '      <span class="badge" id="badge">—</span>',
    '    </span>',
    '  </button>',
    '  <button class="menu close" id="closeBtn" type="button" title="隐藏到托盘" aria-label="隐藏到托盘">✕</button>',
    '  <button class="menu mini" id="miniBtn" type="button" title="收起到小杯排" aria-label="收起到小杯排" data-i18n-title="miniCollapse" data-i18n-aria="miniCollapse"><span></span></button>',
    '  <button class="menu" id="menuBtn" type="button" title="设置" aria-label="设置" data-i18n-title="settings" data-i18n-aria="settings"><span></span><span></span><span></span></button>',
    '  <div class="minibar" id="miniBar" hidden>',
    '    <div class="minicups" id="miniCups"></div>',
    '    <div class="miniacts">',
    '      <button class="miniico" id="miniGear" type="button" title="设置" aria-label="设置" data-i18n-title="settings" data-i18n-aria="settings"><span></span><span></span><span></span></button>',
    '      <button class="miniico plus" id="miniRestore" type="button" title="展开挂件" aria-label="展开挂件" data-i18n-title="miniExpand" data-i18n-aria="miniExpand">+</button>',
    '    </div>',
    '  </div>',
    '</div>',
    '<svg class="mdefs" width="0" height="0" aria-hidden="true" style="position:absolute;width:0;height:0;overflow:hidden">',
    '  <defs><clipPath id="miniClip"><polygon points="3,2 21,2 18.5,24 5.5,24"/></clipPath></defs>',
    '</svg>'
  ].join('')

  var host = document.createElement('div')
  host.id = 'reminder4health-widget'
  host.setAttribute('data-mode', 'boot')
  var shadow = host.attachShadow({ mode: 'open' })
  shadow.innerHTML = TEMPLATE
  document.body.appendChild(host)

  var stack = shadow.getElementById('stack')
  var pet = shadow.getElementById('pet')
  var badge = shadow.getElementById('badge')
  var card = shadow.getElementById('card')
  var cupCard = shadow.getElementById('cupCard')
  var panel = shadow.getElementById('panel')
  var hint = shadow.getElementById('hint')
  var menuBtn = shadow.getElementById('menuBtn')
  var closeBtn = shadow.getElementById('closeBtn')
  var miniBtn = shadow.getElementById('miniBtn')
  var miniBar = shadow.getElementById('miniBar')
  var miniCups = shadow.getElementById('miniCups')
  var miniRestore = shadow.getElementById('miniRestore')
  var miniGear = shadow.getElementById('miniGear')
  var drinkCount = shadow.getElementById('drinkCount')
  var statWork = shadow.getElementById('statWork')
  var statWorkVal = shadow.getElementById('statWorkVal')
  var chair = shadow.getElementById('chair')
  var pc = shadow.getElementById('pc')
  var cup = shadow.getElementById('cup')
  var cupWater = shadow.getElementById('cupWater')
  var resumeBtn = shadow.getElementById('resumeBtn')

  var fields = {
    lang: shadow.getElementById('fLang'),
    interval: shadow.getElementById('fInterval'),
    sound: shadow.getElementById('fSound'),
    volume: shadow.getElementById('fVolume'),
    waterOn: shadow.getElementById('fWaterOn'),
    waterGoal: shadow.getElementById('fWaterGoal'),
    showWork: shadow.getElementById('fShowWork'),
    autoStart: shadow.getElementById('fAutoStart'),
    bgOpacity: shadow.getElementById('fBgOpacity'),
    smartAway: shadow.getElementById('fSmartAway'),
    fullscreenDnd: shadow.getElementById('fFullscreenDnd'),
    awayIdle: shadow.getElementById('fAwayIdle'),
    closeAction: shadow.getElementById('fCloseAction'),
    scale: shadow.getElementById('fScale'),
    font: shadow.getElementById('fFont')
  }
  var scaleVal = shadow.getElementById('fScaleVal')
  var volumeVal = shadow.getElementById('fVolumeVal')
  var fontVal = shadow.getElementById('fFontVal')
  var bgOpacityVal = shadow.getElementById('fBgOpacityVal')
  var idleField = shadow.getElementById('idleField')

  var st = null
  var mode = 'boot'
  var overlay = null          // 'card' | 'cup' | 'panel' | null
  var posePin = null          // { name, until } local transition animation
  var hideTimer = null
  var lastFit = ''
  var fitTimer = null
  var fitPromise = null      // 当前进行中的 fit Promise（含 debounce 与 resize）
  var fitBusy = false
  var fitShowPanel = false   // 打开设置时挂起显示，等目标尺寸的 resize 真正完成后再亮出来
  var panelWindowSize = null
  var swallowPetClickUntil = 0
  var settingsBusy = false
  var pendingSettings = null

  function clampInt(value, min, max, fallback) {
    var n = Number(value)
    if (!isFinite(n)) return fallback
    n = Math.round(n)
    return Math.min(max, Math.max(min, n))
  }

  function langTag() {
    var l = st && st.settings.lang
    if (l === 'zh' || l === 'en') return l
    var n = String((navigator.language) || 'en').toLowerCase()
    return n.indexOf('zh') === 0 ? 'zh' : 'en'
  }

  function t(key) {
    var dict = TEXT[langTag()] || TEXT.zh
    return dict[key] !== undefined ? dict[key] : TEXT.zh[key]
  }

  function miniOn() {
    return !!(st && st.settings.waterOn && st.runtime.mini)
  }

  // ---------- 提示音 ----------

  var audio = null

  function unlockAudio() {
    try {
      var Ctx = window.AudioContext || window.webkitAudioContext
      if (!Ctx) return
      if (!audio) audio = new Ctx()
      if (audio.state === 'suspended') audio.resume()
    } catch (err) {}
  }

  function volumePct() {
    return st ? clampInt(st.settings.volume, 0, 100, 70) : 70
  }

  function playChime() {
    if (!st || !st.settings.sound) return
    if (volumePct() <= 0) return
    unlockAudio()
    if (!audio || audio.state !== 'running') return
    try {
      var t0 = audio.currentTime
      var peak = Math.max(0.02, 0.9 * volumePct() / 100)
      ;[880, 660].forEach(function (freq, i) {
        var at = t0 + i * 0.17
        var osc = audio.createOscillator()
        var gain = audio.createGain()
        osc.type = 'triangle'
        osc.frequency.value = freq
        gain.gain.setValueAtTime(0.0001, at)
        gain.gain.exponentialRampToValueAtTime(peak, at + 0.012)
        gain.gain.exponentialRampToValueAtTime(0.0001, at + 0.24)
        osc.connect(gain)
        gain.connect(audio.destination)
        osc.start(at)
        osc.stop(at + 0.26)
      })
    } catch (err) {}
  }

  // ---------- 文案 / 数字 ----------

  function applyLang() {
    var dict = TEXT[langTag()] || TEXT.zh
    host.setAttribute('lang', langTag() === 'zh' ? 'zh-CN' : 'en')
    Array.prototype.forEach.call(shadow.querySelectorAll('[data-i18n]'), function (el) {
      var v = dict[el.getAttribute('data-i18n')]
      if (typeof v === 'string') el.textContent = v
    })
    Array.prototype.forEach.call(shadow.querySelectorAll('[data-i18n-title]'), function (el) {
      var v = dict[el.getAttribute('data-i18n-title')]
      if (typeof v === 'string') el.title = v
    })
    Array.prototype.forEach.call(shadow.querySelectorAll('[data-i18n-aria]'), function (el) {
      var v = dict[el.getAttribute('data-i18n-aria')]
      if (typeof v === 'string') el.setAttribute('aria-label', v)
    })
    Array.prototype.forEach.call(miniCups.children, function (node, i) {
      node.setAttribute('aria-label', t('cupN')(i + 1))
    })
  }

  function fmtDuration(ms) {
    var m = Math.floor(ms / 60000)
    var h = Math.floor(m / 60)
    return h ? t('durHM')(h, m % 60) : t('durMin')(m)
  }

  function clockText(ts) {
    var d = new Date(ts)
    var hh = String(d.getHours()).padStart(2, '0')
    var mm = String(d.getMinutes()).padStart(2, '0')
    return hh + ':' + mm
  }

  function waterSuffix() {
    return st.settings.waterOn ? t('titleWater')(st.day.drinks, st.settings.waterGoal) : ''
  }

  // ---------- 渲染 ----------

  function setPose(next) {
    mode = next
    host.setAttribute('data-mode', next)
  }

  function syncOpenState() {
    if (overlay) host.setAttribute('data-open', '')
    else host.removeAttribute('data-open')
  }

  function paintCup() {
    var level = 0
    if (st.settings.waterOn) level = Math.min(1, st.day.waterMs / CUP_MS)
    cupWater.style.transform = 'scaleY(' + level.toFixed(4) + ')'
    cupWater.style.opacity = level <= 0.001 ? '0' : '1'
  }

  function renderStats() {
    statWork.hidden = !st.settings.showWork
    statWorkVal.textContent = fmtDuration(st.day.workedMs)
    drinkCount.textContent = String(st.day.drinks)
  }

  function renderBadge() {
    var rt = st.runtime
    var text
    if (rt.away || mode === 'away' || mode === 'leaving' || mode === 'returning') text = t('badgeLeave')
    else if (!rt.pcOn || rt.offWork || mode === 'paused' || mode === 'boot' || mode === 'off') text = t('badgeOff')
    else text = t('badgeWork')
    badge.textContent = text

    var now = Date.now()
    var paused = rt.pausedUntil && now < rt.pausedUntil
    var title
    if (rt.away) title = t('titleAway')
    else if (!rt.pcOn) title = rt.offWork ? t('titleOffWork') : t('titleOff')
    else if (paused) title = t('titlePaused')
    else if (rt.nextDueAt) title = t('titleNext')(clockText(rt.nextDueAt))
    else title = t('titleIdle')
    pet.title = title + waterSuffix()

    if (overlay !== 'panel') return
    renderStats()
    if (rt.away) hint.textContent = t('hintAway')
    else if (!rt.pcOn) hint.textContent = rt.offWork ? t('hintOffWork') : t('hintOff')
    else if (paused) hint.textContent = t('hintPaused')
    else if (rt.nextDueAt) hint.textContent = t('hintNext')(clockText(rt.nextDueAt))
    else hint.textContent = ''
    resumeBtn.hidden = !paused || !rt.pcOn
  }

  function fillForm() {
    if (!st) return
    var s = st.settings
    fields.lang.value = s.lang === 'zh' || s.lang === 'en' ? s.lang : 'auto'
    fields.interval.value = String(clampInt(s.interval, 5, 180, 30))
    fields.sound.checked = !!s.sound
    fields.volume.value = String(clampInt(s.volume, 0, 100, 70))
    volumeVal.textContent = clampInt(s.volume, 0, 100, 70) + '%'
    fields.waterOn.checked = !!s.waterOn
    fields.waterGoal.value = String(clampInt(s.waterGoal, 1, 20, 8))
    fields.showWork.checked = !!s.showWork
    fields.autoStart.checked = !!s.autoStart
    var pct = Math.round(clampInt(Math.round(s.scale * 100), 50, 300, 100))
    fields.scale.value = String(pct)
    scaleVal.textContent = pct + '%'
    var fontPx = clampInt(s.uiFont, 20, 48, 32)
    fields.font.value = String(fontPx)
    fontVal.textContent = fontPx + 'px'
    var bgOpacity = clampInt(s.bgOpacity, 0, 100, 50)
    fields.bgOpacity.value = String(bgOpacity)
    bgOpacityVal.textContent = bgOpacity + '%'
    fields.smartAway.checked = !!s.smartAway
    fields.fullscreenDnd.checked = !!s.fullscreenDnd
    fields.awayIdle.value = String(clampInt(s.awayIdleMinutes, 1, 10, 2))
    idleField.hidden = !s.smartAway
    fields.closeAction.value = s.closeAction === 'quit' ? 'quit' : 'hide'
    renderStats()
  }

  function ensureCups(n) {
    if (miniCups.childElementCount === n) return
    miniCups.textContent = ''
    for (var i = 0; i < n; i++) {
      var b = document.createElement('button')
      b.type = 'button'
      b.className = 'minicup empty'
      b.setAttribute('data-i', String(i))
      b.setAttribute('aria-label', t('cupN')(i + 1))
      b.innerHTML = '<svg viewBox="0 0 24 26" aria-hidden="true">' +
        '<polygon class="mglass" points="3,2 21,2 18.5,24 5.5,24"/>' +
        '<g clip-path="url(#miniClip)"><rect class="mwater" x="3" y="2" width="18" height="22"/></g>' +
        '</svg>'
      b.addEventListener('click', onCupClick)
      miniCups.appendChild(b)
    }
  }

  function renderMini(now) {
    if (!miniOn()) return
    var goal = clampInt(st.settings.waterGoal, 1, 20, 8)
    ensureCups(goal)
    var level = st.settings.waterOn ? Math.min(1, st.day.waterMs / CUP_MS) : 0
    var grow = 1
    if (st.day.fullSince) grow = 1 + Math.min(1, (now - st.day.fullSince) / GROW_MS)
    var kids = miniCups.children
    for (var i = 0; i < kids.length; i++) {
      var b = kids[i]
      var w = b.querySelector('.mwater')
      var active = i === st.day.drinks
      var lvl = active ? level : 0
      b.className = 'minicup' + (i < st.day.drinks ? ' done' : !active ? ' empty' : lvl >= 1 ? ' full' : '')
      w.style.transform = 'scaleY(' + lvl.toFixed(4) + ')'
      w.style.opacity = lvl <= 0.001 ? '0' : '1'
      b.style.transform = 'scale(' + (active ? grow : 1).toFixed(3) + ')'
    }
  }

  function render() {
    if (!st) return
    var s = st.settings
    var rt = st.runtime
    var mini = miniOn()

    if (mini && (overlay === 'card' || overlay === 'cup')) {
      if (overlay === 'card') hideCard()
      else hideCupCard()
    }

    host.toggleAttribute('data-mini', mini)
    host.setAttribute('data-pc', rt.pcOn ? 'on' : 'off')
    miniBar.hidden = !mini
    host.style.setProperty('--ui', clampInt(s.uiFont, 20, 48, 32) + 'px')
    host.style.setProperty('--scale', String(Math.min(3, Math.max(0.5, Number(s.scale) || 1))))
    host.style.setProperty('--bg-opacity', String(clampInt(s.bgOpacity, 0, 100, 50) / 100))

    // × 按钮 tooltip 始终反映当前实际行为，避免“点了没退出”的错觉。
    var closeKey = s.closeAction === 'quit' ? 'closeQuit' : 'closeHide'
    closeBtn.title = t(closeKey)
    closeBtn.setAttribute('aria-label', t(closeKey))

    applyLang()
    paintCup()
    renderMini(Date.now())

    var pose
    if (mini) pose = 'sit'
    else if (!rt.pcOn) pose = rt.offWork ? 'off' : 'boot'
    else if (rt.away) pose = 'away'
    else if (rt.pausedUntil && Date.now() < rt.pausedUntil) pose = 'paused'
    else if (overlay === 'card') pose = 'stand'
    else pose = 'sit'
    if (posePin && Date.now() < posePin.until) pose = posePin.name
    else posePin = null
    setPose(pose)

    renderBadge()
    if (overlay === 'panel' && !isEditing()) fillForm()
    fit()
  }

  function isEditing() {
    var active = shadow.activeElement
    if (!active || !active.tagName) return false
    return active.tagName === 'INPUT' || active.tagName === 'SELECT'
  }

  function holdPose(name, ms) {
    posePin = { name: name, until: Date.now() + ms }
    setPose(name)
    renderBadge()
    setTimeout(function () {
      if (posePin && posePin.name === name) posePin = null
      render()
    }, ms + 30)
  }

  // ---------- 卡片 / 面板 ----------

  function showCard() {
    if (!st) return
    if (miniOn()) { playChime(); return }
    if (overlay === 'panel') closePanel()
    if (overlay === 'cup') hideCupCard()
    overlay = 'card'
    card.hidden = false
    syncOpenState()
    card.classList.remove('show')
    void card.offsetWidth
    card.classList.add('show')
    playChime()
    if (hideTimer) clearTimeout(hideTimer)
    hideTimer = setTimeout(function () {
      hideTimer = null
      hideCard()
    }, AUTO_HIDE_MS)
    render()
  }

  // 满杯轻量卡片：直接记录一杯或仅关掉本次提示；同一时刻只显示一张卡片
  function showCupCard() {
    if (!st) return
    if (miniOn()) { playChime(); return }
    if (overlay === 'panel') closePanel()
    if (overlay === 'card') hideCard()
    overlay = 'cup'
    cupCard.hidden = false
    syncOpenState()
    cupCard.classList.remove('show')
    void cupCard.offsetWidth
    cupCard.classList.add('show')
    playChime()
    render()
  }

  function hideCupCard() {
    cupCard.hidden = true
    cupCard.classList.remove('show')
    if (overlay === 'cup') overlay = null
    syncOpenState()
    if (st) render()
  }

  function hideCard() {
    if (hideTimer) { clearTimeout(hideTimer); hideTimer = null }
    card.hidden = true
    card.classList.remove('show')
    if (overlay === 'card') overlay = null
    syncOpenState()
    if (st) render()
  }

  function closeOverlays() {
    hideCard()
    hideCupCard()
    closePanel()
  }

  function openPanel() {
    if (!st) return
    hideCard()
    hideCupCard()
    overlay = 'panel'
    fillForm()
    // 面板是 position:fixed 且默认 hidden，scrollHeight 为 0；max-height 又受挂件小窗口钳制。
    // 临时 visibility:hidden + 解除 max 约束占位，测出真实内容宽高，再 resize，完成后才显示。
    panel.style.visibility = 'hidden'
    panel.style.maxHeight = 'none'
    panel.style.maxWidth = 'none'
    panel.hidden = false
    var w = Math.ceil(panel.getBoundingClientRect().width)
    var h = Math.ceil(panel.getBoundingClientRect().height)
    panel.hidden = true
    panel.style.visibility = ''
    panel.style.maxHeight = ''
    panel.style.maxWidth = ''
    panelWindowSize = [Math.max(356, w + 16), Math.min(900, h + 16)]
    syncOpenState()
    renderBadge()
    fitShowPanel = true
    fit().then(function () {
      fitShowPanel = false
      if (overlay !== 'panel') return
      panel.hidden = false
      renderBadge()
      render()
    })
  }

  function closePanel() {
    panel.hidden = true
    panelWindowSize = null
    fitShowPanel = false
    if (overlay === 'panel') overlay = null
    syncOpenState()
    if (st) render()
  }


  // ---------- 窗口尺寸：内容变化后请求后端调整（保持右下角锚点） ----------

  function miniWindowSize() {
    var goal = st ? clampInt(st.settings.waterGoal, 1, 20, 8) : 8
    return [74 + goal * 28, MINI_HEIGHT]
  }

  function contentSize() {
    if (fitShowPanel && panelWindowSize) return panelWindowSize
    if (overlay === 'panel' && panelWindowSize) return panelWindowSize
    var width = 0
    var nodes = [pet, card, cupCard, miniBar]
    for (var i = 0; i < nodes.length; i++) {
      var node = nodes[i]
      if (!node || node.hidden) continue
      width = Math.max(width, node.getBoundingClientRect().width)
    }
    var height = stack.getBoundingClientRect().height
    return [Math.ceil(width) + 16, Math.ceil(height) + 16]
  }

  // fit 返回 Promise：合并高频调用并串行 resize；等待期间新的 fit 调用共享同一个 Promise
  function fit() {
    if (!st) return Promise.resolve()
    if (fitPromise) return fitPromise
    fitPromise = new Promise(function (resolve) {
      fitTimer = setTimeout(function () {
        fitTimer = null
        var size = (miniOn() && overlay !== 'panel') ? miniWindowSize() : contentSize()
        var width = Math.min(900, Math.max(120, size[0]))
        var height = Math.min(900, Math.max(60, size[1]))
        var key = width + 'x' + height
        if (key === lastFit) {
          fitPromise = null
          resolve()
          return
        }
        fitBusy = true
        invoke('resize_window', { width: width, height: height }).then(function () {
          lastFit = key
        }).catch(function (err) {
          console.error('resize_window', err)
        }).finally(function () {
          fitBusy = false
          fitPromise = null
          resolve()
          fit()
        })
      }, 100)
    })
    return fitPromise
  }

  // ---------- 命令 ----------

  function call(command, args) {
    return invoke(command, args || {}).then(function (snapshot) {
      st = snapshot
      render()
      return snapshot
    }).catch(function (err) {
      console.error(command, err)
    })
  }

  function pushSettings(next) {
    st.settings = next
    pendingSettings = next
    idleField.hidden = !next.smartAway
    render()
    flushSettings()
  }

  function flushSettings() {
    if (settingsBusy || !pendingSettings) return
    var next = pendingSettings
    pendingSettings = null
    settingsBusy = true
    invoke('update_settings', { settings: next }).then(function (snapshot) {
      if (pendingSettings) snapshot.settings = pendingSettings
      st = snapshot
    }).catch(function (err) {
      console.error('update_settings', err)
    }).finally(function () {
      settingsBusy = false
      render()
      flushSettings()
    })
  }

  function toggleMini(on) {
    lastFit = ''
    call('set_mini', { mini: on }).then(function () {
      lastFit = ''
      fit()
    })
  }

  window.addEventListener('pointerdown', unlockAudio, { once: true, capture: true })
  window.addEventListener('resize', fit)

  // ---------- 交互 ----------

  function onCupClick(event) {
    event.stopPropagation()
    if (!st || !st.settings.waterOn) return
    var i = Number(event.currentTarget.getAttribute('data-i'))
    if (i < st.day.drinks) return
    call('drink_to', { cup: i + 1 })
  }

  shadow.getElementById('ack').addEventListener('click', function () {
    hideCard()
    call('ack')
  })
  shadow.getElementById('snooze').addEventListener('click', function () {
    hideCard()
    call('snooze')
  })
  shadow.getElementById('pauseToday').addEventListener('click', function () {
    hideCard()
    closePanel()
    call('pause_today')
  })

  shadow.getElementById('cupDrink').addEventListener('click', function () {
    hideCupCard()
    call('drink')
  })
  shadow.getElementById('cupGotIt').addEventListener('click', hideCupCard)
  shadow.getElementById('panelClose').addEventListener('click', closePanel)
  resumeBtn.addEventListener('click', function () { call('resume') })
  ;[menuBtn, miniGear].forEach(function (button) {
    button.addEventListener('click', function (event) {
      event.stopPropagation()
      if (overlay === 'panel') closePanel()
      else openPanel()
    })
  })

  miniBtn.addEventListener('click', function (event) {
    event.stopPropagation()
    closeOverlays()
    toggleMini(true)
  })

  closeBtn.addEventListener('click', function (event) {
    event.stopPropagation()
    closeOverlays()
    // 行为（隐藏/退出）由后端按设置决定；× 不假设结果。
    invoke('close_from_button', {}).catch(function (err) {
      console.error('close_from_button', err)
    })
  })

  miniRestore.addEventListener('click', function (event) {
    event.stopPropagation()
    toggleMini(false)
  })

  document.addEventListener('keydown', function (event) {
    if (event.key !== 'Escape') return
    if (overlay === 'panel') { closePanel(); return }
    if (overlay === 'card') hideCard()
    if (overlay === 'cup') hideCupCard()
  })

  document.addEventListener('pointerdown', function (event) {
    if (overlay !== 'panel') return
    var path = event.composedPath ? event.composedPath() : []
    if (path.indexOf(panel) >= 0 || path.indexOf(menuBtn) >= 0 || path.indexOf(miniGear) >= 0) return
    if (path.indexOf(pet) >= 0) swallowPetClickUntil = Date.now() + 600
    closePanel()
  }, true)

  // 窗口拖动：按下后移动超过 4px 才交给系统拖动；短按保留点击语义
  function bindWindowDrag(node, canStart) {
    var drag = null
    node.addEventListener('pointerdown', function (event) {
      if (event.button !== 0) return
      if (canStart && !canStart(event)) return
      drag = { x: event.clientX, y: event.clientY }
    })
    node.addEventListener('pointermove', function (event) {
      if (!drag) return
      if (Math.abs(event.clientX - drag.x) + Math.abs(event.clientY - drag.y) < 4) return
      drag = null
      appWindow.startDragging().catch(function () {})
    })
    node.addEventListener('pointercancel', function () { drag = null })
    return function getDrag() { return drag }
  }

  var petDrag = bindWindowDrag(pet, function (event) {
    return !(event.target.closest && event.target.closest('.hit'))
  })

  pet.addEventListener('pointerup', function (event) {
    var drag = petDrag()
    if (!drag) return
    if (event && Math.abs(event.clientX - drag.x) + Math.abs(event.clientY - drag.y) >= 4) return
    if (Date.now() < swallowPetClickUntil) return
    if (!st || !st.runtime.pcOn || st.runtime.away) return
    closeOverlays()
    holdPose('leaving', 1200)
    call('away')
  })

  var miniDrag = bindWindowDrag(miniBar, function (event) {
    return !(event.target.closest && (event.target.closest('.minicup') || event.target.closest('.miniacts')))
  })
  void miniDrag

  ;[pc, chair, cup].forEach(function (node) {
    node.addEventListener('pointerdown', function (event) { event.stopPropagation() })
  })
  pc.addEventListener('click', function (event) {
    event.stopPropagation()
    if (!st) return
    closeOverlays()
    call('power', { on: !st.runtime.pcOn })
  })
  chair.addEventListener('click', function (event) {
    event.stopPropagation()
    if (!st) return
    if (!st.runtime.away) return
    holdPose('returning', 1200)
    call('back')
  })
  cup.addEventListener('click', function (event) {
    event.stopPropagation()
    if (!st || !st.settings.waterOn) return
    cup.classList.remove('sip')
    void cup.offsetWidth
    cup.classList.add('sip')
    if (st.runtime.pcOn && !st.runtime.away && !miniOn()) holdPose('sip', 1100)
    call('drink')
  })
  ;[pc, chair, cup].forEach(function (node) {
    node.addEventListener('keydown', function (event) {
      if (event.key !== 'Enter' && event.key !== ' ') return
      event.preventDefault()
      node.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    })
  })

  // ---------- 设置表单 ----------

  function readForm() {
    return Object.assign({}, st.settings, {
      lang: fields.lang.value,
      interval: clampInt(fields.interval.value, 5, 180, 30),
      sound: fields.sound.checked,
      volume: clampInt(fields.volume.value, 0, 100, 70),
      waterOn: fields.waterOn.checked,
      waterGoal: clampInt(fields.waterGoal.value, 1, 20, 8),
      showWork: fields.showWork.checked,
      autoStart: fields.autoStart.checked,
      smartAway: fields.smartAway.checked,
      awayIdleMinutes: clampInt(fields.awayIdle.value, 1, 10, 2),
      closeAction: fields.closeAction.value === 'quit' ? 'quit' : 'hide',
      fullscreenDnd: fields.fullscreenDnd.checked
    })
  }

  ;['lang', 'interval', 'sound', 'waterOn', 'waterGoal', 'showWork', 'autoStart', 'smartAway', 'awayIdle', 'closeAction', 'fullscreenDnd'].forEach(function (key) {
    fields[key].addEventListener('change', function () {
      if (!st) return
      pushSettings(readForm())
    })
  })

  fields.volume.addEventListener('input', function () {
    if (!st) return
    volumeVal.textContent = fields.volume.value + '%'
    pushSettings(Object.assign({}, st.settings, { volume: clampInt(fields.volume.value, 0, 100, 70) }))
  })
  fields.volume.addEventListener('change', function () { playChime() })

  fields.bgOpacity.addEventListener('input', function () {
    if (!st) return
    bgOpacityVal.textContent = fields.bgOpacity.value + '%'
    pushSettings(Object.assign({}, st.settings, { bgOpacity: clampInt(fields.bgOpacity.value, 0, 100, 50) }))
  })

  fields.scale.addEventListener('input', function () {
    if (!st) return
    scaleVal.textContent = fields.scale.value + '%'
    pushSettings(Object.assign({}, st.settings, { scale: clampInt(fields.scale.value, 50, 300, 100) / 100 }))
  })

  fields.font.addEventListener('input', function () {
    if (!st) return
    fontVal.textContent = fields.font.value + 'px'
    pushSettings(Object.assign({}, st.settings, { uiFont: clampInt(fields.font.value, 20, 48, 32) }))
  })

  // 滚轮缩放（光标在小人上时），每格 5%
  pet.addEventListener('wheel', function (event) {
    event.preventDefault()
    if (!st) return
    var pct = clampInt(Math.round(st.settings.scale * 100), 50, 300, 100)
    var next = clampInt(pct + (event.deltaY < 0 ? 5 : -5), 50, 300, 100)
    pushSettings(Object.assign({}, st.settings, { scale: next / 100 }))
  }, { passive: false })

  // ---------- 后端事件 ----------

  function onTimerEvent(kind) {
    if (kind === 'Remind' || kind === 'RetryRemind') {
      showCard()
    } else if (kind === 'ReminderHide') {
      hideCard()
      hideCupCard()
    } else if (kind === 'CupFull' || kind === 'CupRetry') {
      showCupCard()
    }
  }

  listen('state-changed', function (event) {
    var settings = st && st.settings
    st = event.payload
    // 拖动时旧请求的快照不能覆盖本地最新值。
    if (settingsBusy && settings) st.settings = settings
    render()
  })

  listen('timer-event', function (event) {
    onTimerEvent(event.payload)
  })

  invoke('get_state').then(function (snapshot) {
    st = snapshot
    render()
  }).catch(function (err) {
    console.error('get_state', err)
  })
})()
