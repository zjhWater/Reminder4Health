// 设置面板独立窗口：读取/保存设置，与主窗口通过 state-changed 同步。
(function () {
  'use strict'
  var core = window.__TAURI__.core
  var eventApi = window.__TAURI__.event
  var invoke = core.invoke
  var listen = eventApi.listen

  var TEXT = {
    zh: {
      lang: '语言', statWork: '今日工作',
      interval: '提醒间隔', unitMinute: '分钟', sound: '提示音', volume: '提示音量',
      waterOn: '喝水提醒', unitCup: '杯', workRecord: '工作记录',
      workRecordAuto: '累计开机且在座的时长', autoStart: '开机自启',
      bgOpacity: '背景透明度', smartAway: '智能休息', awayIdle: '空闲阈值',
      smartAwayHint: '空闲后自动离座，新输入自动回来；锁屏期间不计时',
      fullscreenDnd: '全屏时勿扰',
      fullscreenHint: '全屏时不弹卡片、不发通知、不响提示音；退出全屏后各补一次提醒',
      idleActions: '随机小动作', idleActionsHint: '工作中每隔 3–8 分钟转笔或看一眼手机；尊重减少动态效果设置',
      closeAction: '× 按钮', size: '画面大小', fontSize: '角标字号',
      resume: '恢复提醒',
      durHM: function (h, m) { return h + ' 小时 ' + m + ' 分' },
      durMin: function (m) { return m + ' 分钟' },
      hintAway: '已离开电脑', hintOffWork: '今天已收工', hintOff: '点显示器开始工作',
      hintPaused: '已暂停到今天结束', hintNext: function (c) { return '下次提醒 ' + c }
    },
    en: {
      lang: 'Language', statWork: 'Worked',
      interval: 'Remind every', unitMinute: 'min', sound: 'Sound', volume: 'Volume',
      waterOn: 'Water', unitCup: 'cups', workRecord: 'Work log',
      workRecordAuto: 'desk time since boot', autoStart: 'Launch at login',
      bgOpacity: 'Background opacity', smartAway: 'Smart away', awayIdle: 'Idle threshold',
      smartAwayHint: 'Away after idle, back on new input; no timing while locked',
      fullscreenDnd: 'Do not disturb in fullscreen',
      fullscreenHint: 'No cards, notifications or chimes in fullscreen; each reminder is shown once after leaving fullscreen',
      idleActions: 'Idle gestures', idleActionsHint: 'A pen twirl or a glance at the phone every 3–8 minutes while working; reduced motion is respected',
      closeAction: '× button', size: 'Size', fontSize: 'Badge size',
      resume: 'Resume',
      durHM: function (h, m) { return h + 'h ' + m + 'm' },
      durMin: function (m) { return m + ' min' },
      hintAway: 'Away from desk', hintOffWork: 'Done for today', hintOff: 'Click monitor to start',
      hintPaused: 'Paused until end of day', hintNext: function (c) { return 'Next reminder ' + c }
    }
  }

  var st = null
  var settingsBusy = false
  var pendingSettings = null

  var ids = ['fLang', 'fInterval', 'fSound', 'fVolume', 'fVolumeVal', 'fWaterOn', 'fWaterGoal',
    'drinkCount', 'fShowWork', 'fAutoStart', 'fBgOpacity', 'fBgOpacityVal', 'fSmartAway',
    'fAwayIdle', 'fFullscreenDnd', 'fIdleActions', 'fCloseAction', 'fScale', 'fScaleVal', 'fFont', 'fFontVal',
    'idleField', 'statWork', 'statWorkVal', 'resumeBtn', 'hint']
  var el = {}
  ids.forEach(function (id) { el[id] = document.getElementById(id) })

  function langTag() {
    var l = st && st.settings.lang
    if (l === 'zh' || l === 'en') return l
    return String(navigator.language || 'en').toLowerCase().indexOf('zh') === 0 ? 'zh' : 'en'
  }
  function t(key) { return (TEXT[langTag()] || TEXT.zh)[key] }
  function clampInt(v, min, max, fb) {
    var n = Number(v)
    if (!isFinite(n)) return fb
    return Math.min(max, Math.max(min, Math.round(n)))
  }
  function fmtDuration(ms) {
    var m = Math.floor(ms / 60000), h = Math.floor(m / 60)
    return h ? t('durHM')(h, m % 60) : t('durMin')(m)
  }
  function clockText(ts) {
    var d = new Date(ts)
    return String(d.getHours()).padStart(2, '0') + ':' + String(d.getMinutes()).padStart(2, '0')
  }

  function applyLang() {
    var map = {
      lLang: 'lang', lWork: 'statWork', lInterval: 'interval',
      uMin: 'unitMinute', uMin2: 'unitMinute', lSound: 'sound', lVolume: 'volume',
      lWater: 'waterOn', uCup: 'unitCup', lShowWork: 'workRecord', lWorkAuto: 'workRecordAuto',
      lAutoStart: 'autoStart', lBg: 'bgOpacity', lSmart: 'smartAway', lIdle: 'awayIdle',
      lSmartHint: 'smartAwayHint', lDnd: 'fullscreenDnd', lDndHint: 'fullscreenHint',
      lIdleActions: 'idleActions', lIdleActionsHint: 'idleActionsHint',
      lClose: 'closeAction', lScale: 'size', lFont: 'fontSize'
    }
    Object.keys(map).forEach(function (id) {
      var node = document.getElementById(id)
      if (node) node.textContent = t(map[id])
    })
    el.resumeBtn.textContent = t('resume')
    document.documentElement.lang = langTag() === 'zh' ? 'zh-CN' : 'en'
  }

  function render() {
    if (!st) return
    var s = st.settings, rt = st.runtime
    applyLang()
    el.fLang.value = s.lang === 'zh' || s.lang === 'en' ? s.lang : 'auto'
    el.fInterval.value = String(clampInt(s.interval, 5, 180, 30))
    el.fSound.checked = !!s.sound
    el.fVolume.value = String(clampInt(s.volume, 0, 100, 70))
    el.fVolumeVal.textContent = clampInt(s.volume, 0, 100, 70) + '%'
    el.fWaterOn.checked = !!s.waterOn
    el.fWaterGoal.value = String(clampInt(s.waterGoal, 1, 20, 8))
    el.drinkCount.textContent = String(st.day.drinks)
    el.fShowWork.checked = !!s.showWork
    el.statWork.hidden = !s.showWork
    el.statWorkVal.textContent = fmtDuration(st.day.workedMs)
    el.fAutoStart.checked = !!s.autoStart
    el.fBgOpacity.value = String(clampInt(s.bgOpacity, 0, 100, 50))
    el.fBgOpacityVal.textContent = clampInt(s.bgOpacity, 0, 100, 50) + '%'
    el.fSmartAway.checked = !!s.smartAway
    el.fAwayIdle.value = String(clampInt(s.awayIdleMinutes, 1, 10, 2))
    el.idleField.hidden = !s.smartAway
    el.fFullscreenDnd.checked = !!s.fullscreenDnd
    el.fIdleActions.checked = s.idleActions !== false
    el.fCloseAction.value = s.closeAction === 'quit' ? 'quit' : 'hide'
    var pct = clampInt(Math.round(s.scale * 100), 50, 300, 100)
    el.fScale.value = String(pct)
    el.fScaleVal.textContent = pct + '%'
    var fontPx = clampInt(s.uiFont, 20, 48, 32)
    el.fFont.value = String(fontPx)
    el.fFontVal.textContent = fontPx + 'px'
    var now = Date.now()
    var paused = rt.pausedUntil && now < rt.pausedUntil
    el.resumeBtn.hidden = !paused || !rt.pcOn
    if (rt.away) el.hint.textContent = t('hintAway')
    else if (!rt.pcOn) el.hint.textContent = rt.offWork ? t('hintOffWork') : t('hintOff')
    else if (paused) el.hint.textContent = t('hintPaused')
    else if (rt.nextDueAt) el.hint.textContent = t('hintNext')(clockText(rt.nextDueAt))
    else el.hint.textContent = ''
  }

  function readForm() {
    return Object.assign({}, st.settings, {
      lang: el.fLang.value,
      interval: clampInt(el.fInterval.value, 5, 180, 30),
      sound: el.fSound.checked,
      volume: clampInt(el.fVolume.value, 0, 100, 70),
      waterOn: el.fWaterOn.checked,
      waterGoal: clampInt(el.fWaterGoal.value, 1, 20, 8),
      showWork: el.fShowWork.checked,
      autoStart: el.fAutoStart.checked,
      bgOpacity: clampInt(el.fBgOpacity.value, 0, 100, 50),
      smartAway: el.fSmartAway.checked,
      awayIdleMinutes: clampInt(el.fAwayIdle.value, 1, 10, 2),
      fullscreenDnd: el.fFullscreenDnd.checked,
      idleActions: el.fIdleActions.checked,
      closeAction: el.fCloseAction.value === 'quit' ? 'quit' : 'hide',
      scale: clampInt(el.fScale.value, 50, 300, 100) / 100,
      uiFont: clampInt(el.fFont.value, 20, 48, 32)
    })
  }

  function pushSettings(next) {
    st.settings = next
    pendingSettings = next
    el.idleField.hidden = !next.smartAway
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

  ;['fLang', 'fInterval', 'fSound', 'fWaterOn', 'fWaterGoal', 'fShowWork', 'fAutoStart',
    'fSmartAway', 'fAwayIdle', 'fFullscreenDnd', 'fIdleActions', 'fCloseAction'].forEach(function (id) {
    el[id].addEventListener('change', function () { if (st) pushSettings(readForm()) })
  })
  ;['fVolume', 'fBgOpacity', 'fScale', 'fFont'].forEach(function (id) {
    el[id].addEventListener('input', function () { if (st) pushSettings(readForm()) })
  })

  el.resumeBtn.addEventListener('click', function () {
    invoke('resume').then(function (snapshot) { st = snapshot; render() }).catch(function () {})
  })

  listen('state-changed', function (event) {
    var settings = st && st.settings
    st = event.payload
    if (settingsBusy && settings) st.settings = settings
    render()
  })

  function loadState() {
    invoke('get_state').then(function (snapshot) {
      st = snapshot
      render()
    }).catch(function (err) {
      console.error('get_state', err)
    })
  }
  window.addEventListener('app-page-loaded', loadState)
  // 配置窗口随应用启动提前加载；状态就绪事件负责首次读取。
})()
