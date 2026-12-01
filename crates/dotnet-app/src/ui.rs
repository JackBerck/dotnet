//! Embedded HTML/CSS/JS single-page dashboard (Windows 7 "Aero Basic" inspired look).

pub const DASHBOARD_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>Dotnet</title>
<link rel="icon" type="image/x-icon" href="/favicon.ico">
<style>
  :root {
    --font: "Segoe UI", Tahoma, Verdana, sans-serif;
    --window: #f0f0f0;
    --surface: #ffffff;
    --text: #1e1e1e;
    --text-soft: #5a5a5a;
    --heading: #1e3287;
    --link: #0066cc;
    --border: #d5dfe5;
    --border-strong: #a0afc3;
    --select-border: #7da2ce;
    --select-bg: linear-gradient(#dcebfc, #c1dbfc);
    --hover-border: #b8d6fb;
    --hover-bg: linear-gradient(#f2f8fe, #e3effd);
    --ok: #2e8b2e;
    --warn: #b8860b;
    --bad: #c0392b;
  }
  * { box-sizing: border-box; }
  html, body { margin: 0; height: 100%; }
  body {
    font: 12px/1.45 var(--font);
    color: var(--text);
    background: var(--window);
    overflow: hidden;
    -webkit-user-select: none; user-select: none;
  }
  input, textarea, select, button { font: inherit; }
  .app { display: flex; flex-direction: column; height: 100vh; }

  /* ---------- Command bar (Explorer style) ---------- */
  .cmdbar {
    display: flex; align-items: center; gap: 2px;
    height: 34px; padding: 0 8px;
    background: linear-gradient(#fafcfe 0%, #e8f0f9 49%, #dce7f5 50%, #d7e3f3 100%);
    border-bottom: 1px solid var(--border-strong);
    color: #1e395b;
    flex-shrink: 0;
  }
  .brand { display: flex; align-items: center; gap: 6px; font-weight: 600; padding-right: 10px; margin-right: 4px; border-right: 1px solid #b9c9de; height: 22px; }
  .brand img { width: 18px; height: 18px; }
  .cmd {
    display: inline-flex; align-items: center; gap: 5px;
    height: 24px; padding: 0 9px;
    border: 1px solid transparent; border-radius: 3px;
    background: transparent; color: #1e395b; cursor: default;
  }
  .cmd:hover { border-color: #a9bfd6; background: linear-gradient(#fdfeff, #e7eff8 50%, #d9e5f3 51%, #e2ecf7); box-shadow: inset 0 0 0 1px rgba(255,255,255,.7); }
  .cmd:active { background: linear-gradient(#c8d9ed, #d9e6f4); border-color: #7f9db9; }
  .cmd svg { width: 16px; height: 16px; }
  .cmd-sep { width: 1px; height: 20px; background: #b9c9de; margin: 0 4px; box-shadow: 1px 0 0 #fff; }
  .cmd-right { margin-left: auto; display: flex; align-items: center; gap: 6px; }

  /* ---------- Layout ---------- */
  .main { flex: 1; display: flex; min-height: 0; }
  .navpane {
    width: 210px; flex-shrink: 0; overflow-y: auto;
    background: linear-gradient(180deg, #f4f8fd 0%, #e4edf8 100%);
    border-right: 1px solid #c5d5e6;
    padding: 10px 6px;
  }
  .nav-group { color: #1e3287; font-weight: 600; padding: 8px 8px 3px; font-size: 11px; text-transform: none; }
  .nav-item {
    display: flex; align-items: center; gap: 8px;
    width: 100%; height: 26px; padding: 0 8px; margin: 1px 0;
    border: 1px solid transparent; border-radius: 3px;
    background: transparent; color: var(--text); text-align: left; cursor: default;
  }
  .nav-item svg { width: 16px; height: 16px; flex-shrink: 0; }
  .nav-item:hover { border-color: var(--hover-border); background: var(--hover-bg); }
  .nav-item.active { border-color: var(--select-border); background: var(--select-bg); }
  .nav-item .count { margin-left: auto; color: var(--text-soft); font-size: 11px; }

  .content { flex: 1; overflow-y: auto; background: var(--surface); }
  .page { display: none; padding: 16px 22px 28px; max-width: 1280px; }
  .page.active { display: block; }
  .page-head { display: flex; align-items: flex-end; justify-content: space-between; gap: 16px; margin-bottom: 14px; padding-bottom: 10px; border-bottom: 1px solid #e3e8ee; }
  h1 { font-size: 18px; font-weight: 400; color: var(--heading); margin: 0 0 2px; }
  .sub { color: var(--text-soft); margin: 0; }
  .head-actions { display: flex; gap: 6px; flex-wrap: wrap; }

  /* ---------- Buttons (Win7 push buttons) ---------- */
  .btn {
    display: inline-flex; align-items: center; justify-content: center; gap: 5px;
    min-width: 75px; height: 23px; padding: 0 10px;
    border: 1px solid #707070; border-radius: 3px;
    background: linear-gradient(#f2f2f2 0%, #ebebeb 50%, #dddddd 51%, #cfcfcf 100%);
    box-shadow: inset 0 0 0 1px rgba(255,255,255,.75);
    color: #000; cursor: default; white-space: nowrap;
  }
  .btn:hover { border-color: #3c7fb1; background: linear-gradient(#eaf6fd 0%, #d9f0fc 50%, #bee6fd 51%, #a7d9f5 100%); }
  .btn:active { border-color: #2c628b; background: linear-gradient(#e5f4fc 0%, #c4e5f6 50%, #98d1ef 51%, #68b3db 100%); box-shadow: inset 1px 1px 2px rgba(0,0,0,.2); }
  .btn:focus-visible { outline: 1px dotted #000; outline-offset: -4px; }
  .btn.default { border-color: #3c7fb1; box-shadow: inset 0 0 0 1px #a6d4f1; }
  .btn:disabled { color: #8d8d8d; border-color: #adb2b5; background: #f4f4f4; box-shadow: none; }
  .btn.sm { min-width: 0; height: 21px; padding: 0 8px; }
  .btn.danger:hover { border-color: #b03a2e; background: linear-gradient(#fdeceb, #f9d4d0 50%, #f4bcb6 51%, #f0a8a0); }
  .linkbtn { background: none; border: 0; color: var(--link); padding: 0; cursor: pointer; }
  .linkbtn:hover { text-decoration: underline; }

  /* ---------- Inputs ---------- */
  .input, .select, textarea.input {
    height: 23px; padding: 0 5px;
    border: 1px solid #abadb3; border-top-color: #8e8f8f; border-radius: 2px;
    background: #fff; color: var(--text);
    -webkit-user-select: text; user-select: text;
  }
  .input:hover, .select:hover { border-color: #5794bf; }
  .input:focus, .select:focus, textarea.input:focus { outline: none; border-color: #3d7bad; }
  textarea.input { height: auto; padding: 5px; font: 12px/1.5 Consolas, "Courier New", monospace; resize: vertical; width: 100%; }
  label.check { display: inline-flex; align-items: center; gap: 6px; }

  /* ---------- Group box ---------- */
  fieldset.group { border: 1px solid var(--border); border-radius: 3px; padding: 8px 12px 12px; margin: 0 0 14px; box-shadow: 1px 1px 0 #fff inset; }
  fieldset.group > legend { padding: 0 4px; color: var(--heading); }
  .grid-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .kv { display: grid; grid-template-columns: 130px 1fr; gap: 4px 12px; }
  .kv dt { color: var(--text-soft); }
  .kv dd { margin: 0; word-break: break-all; -webkit-user-select: text; user-select: text; }

  /* ---------- ListView ---------- */
  .listview { border: 1px solid #828790; background: #fff; overflow: auto; }
  table.lv { width: 100%; border-collapse: separate; border-spacing: 0; }
  table.lv th {
    position: sticky; top: 0; z-index: 1;
    height: 24px; padding: 0 8px; text-align: left; font-weight: 400; color: #4c607a;
    background: linear-gradient(#ffffff 0%, #ffffff 50%, #f7f8fa 51%, #f1f2f4 100%);
    border-bottom: 1px solid #d5d5d5; border-right: 1px solid #e5e5e5; white-space: nowrap;
  }
  table.lv th:last-child { border-right: 0; }
  table.lv td { height: 26px; padding: 2px 8px; border: 1px solid transparent; border-width: 1px 0; white-space: nowrap; }
  table.lv tbody tr:hover td { background: var(--hover-bg); border-color: var(--hover-border); }
  table.lv tbody tr:hover td:first-child { border-left: 1px solid var(--hover-border); border-radius: 2px 0 0 2px; }
  table.lv tbody tr:hover td:last-child { border-right: 1px solid var(--hover-border); border-radius: 0 2px 2px 0; }
  table.lv td.right, table.lv th.right { text-align: right; }
  table.lv td.path { color: var(--text-soft); max-width: 380px; overflow: hidden; text-overflow: ellipsis; }
  table.lv .actions { display: inline-flex; gap: 4px; }
  .empty { padding: 22px; text-align: center; color: var(--text-soft); }
  .mono { font-family: Consolas, "Courier New", monospace; }

  /* ---------- Status LED & tags ---------- */
  .led { display: inline-block; width: 10px; height: 10px; border-radius: 50%; vertical-align: -1px; margin-right: 6px; border: 1px solid rgba(0,0,0,.35); }
  .led.on { background: radial-gradient(circle at 35% 35%, #c8ffc8, #2fb52f 60%, #127512); }
  .led.off { background: radial-gradient(circle at 35% 35%, #f4f4f4, #b5b5b5 60%, #888); }
  .led.warn { background: radial-gradient(circle at 35% 35%, #fff3c4, #e5b21f 60%, #a47700); }
  .tag { display: inline-block; padding: 0 6px; border: 1px solid #c9d6e3; border-radius: 2px; background: #f3f7fb; color: #33475f; font-size: 11px; line-height: 16px; }
  .tag.active { border-color: #7fb27f; background: #eaf6ea; color: #1f6b1f; }
  .tag.lts { border-color: #9ab6d8; background: #eaf2fb; color: #1e3f73; }
  .tag.warn { border-color: #e0c27a; background: #fff8e1; color: #7a5a00; }

  /* ---------- Info bar ---------- */
  .infobar { display: flex; gap: 8px; align-items: flex-start; padding: 7px 10px; margin-bottom: 12px; border: 1px solid #e3c55e; background: #fffbe0; border-radius: 2px; }
  .infobar.blue { border-color: #9cc3e5; background: #eef6fd; }
  .infobar b { font-weight: 600; }

  /* ---------- Progress bar (Win7 green) ---------- */
  .progress { position: relative; width: 150px; height: 15px; border: 1px solid #bcbcbc; border-radius: 3px; background: linear-gradient(#f3f3f3, #e0e0e0); overflow: hidden; display: inline-block; vertical-align: middle; }
  .progress > i { position: absolute; inset: 0 auto 0 0; background: linear-gradient(#a8eba8 0%, #37d737 45%, #06b025 46%, #12c935 100%); transition: width .3s; }
  .progress > i::after { content: ""; position: absolute; inset: 0; background: linear-gradient(90deg, transparent, rgba(255,255,255,.55), transparent); animation: sheen 1.8s linear infinite; }
  @keyframes sheen { from { transform: translateX(-100%); } to { transform: translateX(100%); } }

  /* ---------- Tools split view ---------- */
  .split { display: grid; grid-template-columns: 270px 1fr; gap: 14px; align-items: start; }
  .toollist { height: calc(100vh - 205px); min-height: 320px; }
  .toolrow { display: flex; align-items: center; gap: 8px; padding: 4px 6px; margin: 1px; border: 1px solid transparent; border-radius: 3px; }
  .toolrow:hover { border-color: var(--hover-border); background: var(--hover-bg); }
  .toolrow.active { border-color: var(--select-border); background: var(--select-bg); }
  .toolrow .ico { width: 26px; height: 26px; border-radius: 3px; display: grid; place-items: center; color: #fff; font-weight: 700; font-size: 11px; border: 1px solid rgba(0,0,0,.2); box-shadow: inset 0 1px 0 rgba(255,255,255,.35); flex-shrink: 0; }
  .toolrow .meta { min-width: 0; flex: 1; }
  .toolrow .name { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .toolrow .ver { color: var(--text-soft); font-size: 11px; }
  .toolrow.muted .name { color: #8a8a8a; }
  .tool-head { display: flex; align-items: center; gap: 12px; margin-bottom: 12px; }
  .tool-head .ico { width: 40px; height: 40px; font-size: 15px; border-radius: 4px; display: grid; place-items: center; color: #fff; font-weight: 700; border: 1px solid rgba(0,0,0,.2); }
  .tool-head h2 { margin: 0; font-size: 15px; font-weight: 400; color: var(--heading); }
  .filterbar { display: flex; gap: 6px; margin-bottom: 6px; }
  .filterbar .input { flex: 1; min-width: 0; }

  /* ---------- Tabs (PHP) ---------- */
  .tabs { display: flex; gap: 0; padding-left: 4px; border-bottom: 1px solid #898c95; }
  .tab { height: 23px; padding: 0 14px; margin-right: -1px; border: 1px solid #898c95; border-bottom: 0; border-radius: 3px 3px 0 0; background: linear-gradient(#f2f2f2, #dcdcdc); position: relative; top: 1px; cursor: default; }
  .tab:hover { background: linear-gradient(#eaf6fd, #bee6fd); }
  .tab.active { background: #fff; height: 25px; top: 1px; margin-top: -2px; z-index: 1; }
  .tabpanel { border: 1px solid #898c95; border-top: 0; padding: 12px; background: #fff; display: none; }
  .tabpanel.active { display: block; }
  .settings-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 10px; }
  .setting { border: 1px solid var(--border); border-radius: 3px; padding: 8px 10px; }
  .setting .k { font-weight: 600; }
  .setting p { margin: 2px 0 6px; color: var(--text-soft); font-size: 11px; }
  .setting .input, .setting .select { width: 100%; }

  /* ---------- Log console ---------- */
  .console { height: calc(100vh - 210px); min-height: 280px; overflow: auto; padding: 6px 8px; font: 12px/1.5 Consolas, "Courier New", monospace; -webkit-user-select: text; user-select: text; }
  .console .l-ok { color: #1f7a1f; } .console .l-err { color: #b22222; } .console .l-warn { color: #8a6d00; } .console .l-info { color: #1e3f73; }

  /* ---------- Status bar ---------- */
  .statusbar { display: flex; height: 23px; flex-shrink: 0; border-top: 1px solid #d7d7d7; background: linear-gradient(#f6f6f6, #e9e9e9); color: #333; }
  .statusbar > div { display: flex; align-items: center; gap: 6px; padding: 0 10px; border-right: 1px solid #cfcfcf; box-shadow: 1px 0 0 #fff; white-space: nowrap; }
  .statusbar > div:first-child { flex: 1; }
  .statusbar > div:last-child { border-right: 0; }

  /* ---------- Dialog (Aero title bar) ---------- */
  .overlay { position: fixed; inset: 0; background: rgba(0,0,0,.18); display: none; align-items: center; justify-content: center; z-index: 50; }
  .overlay.open { display: flex; }
  .dialog { width: 460px; max-width: calc(100vw - 32px); border: 1px solid #6d8fb9; border-radius: 6px; background: linear-gradient(#cfe2f7, #b4cfee); padding: 0 7px 7px; box-shadow: 0 6px 24px rgba(0,0,0,.35); }
  .dialog.wide { width: 760px; }
  .dialog-title { display: flex; align-items: center; height: 28px; color: #1b1b1b; text-shadow: 0 0 8px #fff; padding-left: 2px; }
  .dialog-title span { flex: 1; }
  .xbtn { width: 43px; height: 18px; margin-top: -6px; border: 1px solid #6b2e24; border-top: 0; border-radius: 0 0 4px 4px; background: linear-gradient(#e8a493 0%, #d47a68 45%, #c75050 50%, #d0624c 100%); color: #fff; font-weight: 700; line-height: 14px; cursor: default; }
  .xbtn:hover { background: linear-gradient(#f0b5a5, #e08d7a 45%, #e04343 50%, #ea6b52 100%); }
  .dialog-body { background: #fff; border: 1px solid #8aa6c8; padding: 14px; max-height: 70vh; overflow: auto; }
  .dialog-foot { display: flex; justify-content: flex-end; gap: 6px; padding: 9px 10px; background: #f0f0f0; border: 1px solid #8aa6c8; border-top: 1px solid #dfdfdf; }
  .form-row { display: grid; grid-template-columns: 110px 1fr; align-items: center; gap: 8px; margin-bottom: 8px; }
  .form-row .input { width: 100%; }

  /* ---------- Balloon notification ---------- */
  .balloon { position: fixed; right: 14px; bottom: 34px; width: 320px; padding: 9px 12px; border: 1px solid #767676; border-radius: 4px; background: linear-gradient(#ffffff, #e4e5f0); box-shadow: 2px 3px 8px rgba(0,0,0,.25); z-index: 60; display: none; }
  .balloon.show { display: block; animation: fade .15s ease-out; }
  .balloon .t { font-weight: 600; margin-bottom: 2px; }
  .balloon.err .t { color: var(--bad); }
  @keyframes fade { from { opacity: 0; transform: translateY(6px); } to { opacity: 1; transform: none; } }

  @media (max-width: 900px) {
    .navpane { width: 168px; }
    .split, .grid-2 { grid-template-columns: 1fr; }
    .toollist { height: 240px; }
  }
</style>
</head>
<body>
<div class="app">
  <div class="cmdbar">
    <div class="brand"><img src="/api/app/icon.png" alt=""><span>Dotnet</span></div>
    <button class="cmd" onclick="startAll()" title="Start all services of the active profile">
      <svg viewBox="0 0 16 16"><path d="M4 2.5v11l9-5.5z" fill="#2e9b2e" stroke="#1d6b1d"/></svg>Start All</button>
    <button class="cmd" onclick="stopAll()" title="Stop all services">
      <svg viewBox="0 0 16 16"><rect x="3" y="3" width="10" height="10" rx="1" fill="#d24a3c" stroke="#8f2a20"/></svg>Stop All</button>
    <button class="cmd" onclick="reloadNginx()">
      <svg viewBox="0 0 16 16"><path d="M13 8a5 5 0 1 1-1.5-3.6M13 2.5v3h-3" fill="none" stroke="#2a6db5" stroke-width="1.6"/></svg>Reload Nginx</button>
    <div class="cmd-sep"></div>
    <button class="cmd" onclick="openTerminal()" title="Open a console with the Dotnet tool scope (active versions first on PATH)">
      <svg viewBox="0 0 16 16"><rect x="1.5" y="2.5" width="13" height="11" rx="1" fill="#1f2a36" stroke="#0e141a"/><path d="M4 6l2 2-2 2M7.5 10.5h4" stroke="#cfe" fill="none"/></svg>Terminal</button>
    <button class="cmd" onclick="syncTools(true)" title="Scan this PC for installed languages, runtimes and servers">
      <svg viewBox="0 0 16 16"><circle cx="7" cy="7" r="4.2" fill="#e8f2fc" stroke="#2a6db5" stroke-width="1.5"/><path d="M10.2 10.2l3.6 3.6" stroke="#2a6db5" stroke-width="2"/></svg>Sync Tools</button>
    <div class="cmd-right">
      <span>Profile:</span>
      <select id="profile" class="select" onchange="changeProfile(this.value)">
        <option value="standalone">Local (standalone)</option>
        <option value="docker">Docker</option>
      </select>
    </div>
  </div>

  <div class="main">
    <nav class="navpane" id="nav">
      <div class="nav-group">Server</div>
      <button class="nav-item active" data-page="services"><svg viewBox="0 0 16 16"><rect x="2" y="2" width="12" height="5" rx="1" fill="#dfe9f5" stroke="#4a6f98"/><rect x="2" y="9" width="12" height="5" rx="1" fill="#dfe9f5" stroke="#4a6f98"/><circle cx="4.5" cy="4.5" r="1" fill="#2fb52f"/><circle cx="4.5" cy="11.5" r="1" fill="#2fb52f"/></svg>Services<span class="count" id="nav-svc"></span></button>
      <button class="nav-item" data-page="projects"><svg viewBox="0 0 16 16"><path d="M1.5 4.5h5l1.5 1.5h6.5v7.5h-13z" fill="#f6d47a" stroke="#b58a1c"/></svg>Projects<span class="count" id="nav-proj"></span></button>
      <div class="nav-group">Environment</div>
      <button class="nav-item" data-page="tools"><svg viewBox="0 0 16 16"><path d="M2 5l6-3 6 3v6l-6 3-6-3z" fill="#e6d3b3" stroke="#8a6a3a"/><path d="M2 5l6 3 6-3M8 8v6" stroke="#8a6a3a" fill="none"/></svg>Tools &amp; Versions<span class="count" id="nav-tools"></span></button>
      <button class="nav-item" data-page="php"><svg viewBox="0 0 16 16"><ellipse cx="8" cy="8" rx="7" ry="4.5" fill="#8892bf" stroke="#4f5b93"/><text x="8" y="10.3" font-size="5.6" text-anchor="middle" fill="#fff" font-family="Segoe UI" font-weight="700">php</text></svg>PHP Configuration</button>
      <div class="nav-group">System</div>
      <button class="nav-item" data-page="hosts"><svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="6.2" fill="#d8ecfb" stroke="#2a6db5"/><path d="M1.8 8h12.4M8 1.8c2.4 2.6 2.4 9.8 0 12.4M8 1.8c-2.4 2.6-2.4 9.8 0 12.4" stroke="#2a6db5" fill="none"/></svg>Hosts File</button>
      <button class="nav-item" data-page="diagnostics"><svg viewBox="0 0 16 16"><path d="M1 9h3l2-5 3 9 2-6 1 2h3" stroke="#c0392b" stroke-width="1.5" fill="none"/></svg>Diagnostics</button>
      <button class="nav-item" data-page="logs"><svg viewBox="0 0 16 16"><rect x="2.5" y="1.5" width="11" height="13" fill="#fff" stroke="#6f7f91"/><path d="M5 5h6M5 8h6M5 11h4" stroke="#6f7f91"/></svg>Event Log</button>
      <button class="nav-item" data-page="settings"><svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="2.4" fill="none" stroke="#56677a" stroke-width="1.5"/><path d="M8 1.5v2.2M8 12.3v2.2M1.5 8h2.2M12.3 8h2.2M3.4 3.4l1.6 1.6M11 11l1.6 1.6M3.4 12.6L5 11M11 5l1.6-1.6" stroke="#56677a" stroke-width="1.5"/></svg>Settings</button>
    </nav>

    <main class="content" id="content">
      <!-- Services -->
      <section class="page active" id="page-services">
        <div class="page-head">
          <div><h1>Services</h1><p class="sub">Start, stop and monitor the local web stack. Status is checked against live TCP listeners.</p></div>
          <div class="head-actions">
            <button class="btn default" onclick="startAll()">Start All</button>
            <button class="btn" onclick="stopAll()">Stop All</button>
          </div>
        </div>
        <div class="listview"><table class="lv">
          <thead><tr><th style="width:34%">Service</th><th>Type</th><th>Port</th><th>PID</th><th>Status</th><th class="right">Actions</th></tr></thead>
          <tbody id="svc-body"><tr><td colspan="6" class="empty">Loading...</td></tr></tbody>
        </table></div>
      </section>

      <!-- Projects -->
      <section class="page" id="page-projects">
        <div class="page-head">
          <div><h1>Projects</h1><p class="sub">Registered sites. Frameworks are detected automatically when you add a folder.</p></div>
          <div class="head-actions"><button class="btn default" onclick="openDialog('dlg-project')">Add Project...</button></div>
        </div>
        <div class="listview"><table class="lv">
          <thead><tr><th>Name</th><th>Framework</th><th>Host</th><th>Path</th><th class="right">Actions</th></tr></thead>
          <tbody id="proj-body"><tr><td colspan="5" class="empty">Loading...</td></tr></tbody>
        </table></div>
      </section>

      <!-- Tools -->
      <section class="page" id="page-tools">
        <div class="page-head">
          <div><h1>Tools &amp; Versions</h1><p class="sub">Languages, runtimes and servers found on this PC (PATH, nvm, scoop, Laragon, XAMPP, Program Files...) plus downloadable versions. Switch the active version at any time.</p></div>
          <div class="head-actions"><button class="btn" onclick="syncTools(true)">Sync Now</button></div>
        </div>
        <div class="split">
          <div>
            <div class="filterbar">
              <input class="input" id="tool-filter" placeholder="Search tools" oninput="renderToolList()">
            </div>
            <label class="check" style="margin-bottom:6px"><input type="checkbox" id="tool-show-all" checked onchange="renderToolList()"> Show tools that are not installed</label>
            <div class="listview toollist" id="tool-list"></div>
          </div>
          <div id="tool-detail"><div class="empty">Select a tool on the left.</div></div>
        </div>
      </section>

      <!-- PHP -->
      <section class="page" id="page-php">
        <div class="page-head">
          <div><h1>PHP Configuration</h1><p class="sub">Edits the php.ini of the <b>active</b> PHP version. Switch versions on the Tools &amp; Versions page.</p></div>
          <div class="head-actions">
            <button class="btn" onclick="applyPhpPreset('development')">Development Preset</button>
            <button class="btn" onclick="applyPhpPreset('production')">Production Preset</button>
            <button class="btn" onclick="openRawIni()">Edit php.ini...</button>
          </div>
        </div>
        <fieldset class="group"><legend>Runtime</legend>
          <dl class="kv">
            <dt>Status</dt><dd id="php-status">-</dd>
            <dt>Version</dt><dd id="php-ver">-</dd>
            <dt>Directory</dt><dd id="php-dir">-</dd>
            <dt>php.ini</dt><dd id="php-ini">-</dd>
          </dl>
        </fieldset>
        <div class="tabs">
          <button class="tab active" data-ptab="settings" onclick="phpTab('settings')">Common Settings</button>
          <button class="tab" data-ptab="ext" onclick="phpTab('ext')">Extensions (<span id="php-ext-count">0</span>)</button>
        </div>
        <div class="tabpanel active" id="ptab-settings">
          <div class="settings-grid" id="php-settings"></div>
          <div style="display:flex; justify-content:flex-end; margin-top:12px"><button class="btn default" onclick="savePhpSettings()">Apply</button></div>
        </div>
        <div class="tabpanel" id="ptab-ext">
          <div class="filterbar"><input class="input" placeholder="Filter extensions" oninput="renderPhpExt(this.value)"></div>
          <div class="listview" style="max-height:420px"><table class="lv">
            <thead><tr><th>Extension</th><th>File</th><th>Status</th><th class="right">Action</th></tr></thead>
            <tbody id="php-ext-body"></tbody>
          </table></div>
        </div>
      </section>

      <!-- Hosts -->
      <section class="page" id="page-hosts">
        <div class="page-head">
          <div><h1>Hosts File</h1><p class="sub">Entries in C:\Windows\System32\drivers\etc\hosts. Changes require Administrator rights.</p></div>
          <div class="head-actions">
            <button class="btn default" onclick="openHostDialog()">Add Entry...</button>
            <button class="btn" onclick="openRawHosts()">Edit Raw...</button>
          </div>
        </div>
        <div class="listview"><table class="lv">
          <thead><tr><th>IP Address</th><th>Hostname</th><th>Status</th><th>Owner</th><th class="right">Actions</th></tr></thead>
          <tbody id="hosts-body"></tbody>
        </table></div>
      </section>

      <!-- Diagnostics -->
      <section class="page" id="page-diagnostics">
        <div class="page-head">
          <div><h1>Diagnostics</h1><p class="sub">Listening ports and PATH conflicts between user and system installs.</p></div>
          <div class="head-actions"><button class="btn" onclick="loadDiagnostics()">Refresh</button></div>
        </div>
        <div class="grid-2">
          <fieldset class="group"><legend>Listening TCP Ports</legend>
            <div class="listview" style="max-height:440px"><table class="lv">
              <thead><tr><th>Port</th><th>PID</th><th>Local Address</th></tr></thead>
              <tbody id="ports-body"></tbody>
            </table></div>
          </fieldset>
          <fieldset class="group"><legend>PATH Conflicts</legend>
            <div class="listview" style="max-height:440px"><table class="lv">
              <thead><tr><th>Binary</th><th>User PATH</th><th>System PATH</th><th>Status</th></tr></thead>
              <tbody id="shadow-body"></tbody>
            </table></div>
          </fieldset>
        </div>
      </section>

      <!-- Logs -->
      <section class="page" id="page-logs">
        <div class="page-head">
          <div><h1>Event Log</h1><p class="sub">Activity recorded by Dotnet during this session.</p></div>
          <div class="head-actions"><button class="btn" onclick="clearLogs()">Clear</button></div>
        </div>
        <div class="listview console" id="log-box"></div>
      </section>

      <!-- Settings -->
      <section class="page" id="page-settings">
        <div class="page-head">
          <div><h1>Settings</h1><p class="sub">Startup behaviour, the scoped tool environment and application info.</p></div>
        </div>
        <fieldset class="group"><legend>Startup</legend>
          <label class="check"><input type="checkbox" id="autostart" onchange="setAutostart(this.checked)"> Start Dotnet minimized when I sign in to Windows</label>
        </fieldset>
        <fieldset class="group"><legend>Tool Environment</legend>
          <p class="sub" style="margin-bottom:8px">Like Laragon, Dotnet keeps its own scope: the active version of every tool is placed first on PATH in Dotnet terminals, regardless of the system PATH order. Tools are re-discovered automatically every 10 minutes.</p>
          <dl class="kv" id="env-info"><dt>Scripts</dt><dd>-</dd></dl>
          <div style="margin-top:10px; display:flex; gap:6px">
            <button class="btn" onclick="openTerminal()">Open Terminal</button>
            <button class="btn" onclick="syncTools(true)">Sync Tools Now</button>
          </div>
          <div class="listview" style="margin-top:10px; max-height:260px"><table class="lv">
            <thead><tr><th>Tool</th><th>Version</th><th>PATH entries</th></tr></thead>
            <tbody id="env-body"></tbody>
          </table></div>
        </fieldset>
        <fieldset class="group"><legend>Updates</legend>
          <p class="sub" style="margin-bottom:8px" id="upd-text">Check GitHub Releases for a newer Dotnet build. Updates are SHA-256 verified.</p>
          <div style="display:flex; gap:6px; align-items:center">
            <button class="btn" id="upd-check" onclick="checkUpdate()">Check for Updates</button>
            <button class="btn default" id="upd-install" style="display:none" onclick="installUpdate()">Install</button>
          </div>
        </fieldset>
        <fieldset class="group"><legend>About</legend>
          <dl class="kv">
            <dt>Version</dt><dd id="about-ver">-</dd>
            <dt>Data directory</dt><dd id="about-data">-</dd>
            <dt>Privileges</dt><dd id="about-elev">-</dd>
            <dt>Dashboard API</dt><dd id="about-api">-</dd>
          </dl>
        </fieldset>
      </section>
    </main>
  </div>

  <div class="statusbar">
    <div id="sb-text">Ready</div>
    <div id="sb-jobs" style="display:none"></div>
    <div><span class="led off" id="sb-led"></span><span id="sb-svc">Services: -</span></div>
    <div id="sb-profile">Profile: -</div>
    <div id="sb-ver">Dotnet</div>
  </div>
</div>

<!-- Dialogs -->
<div class="overlay" id="dlg-project"><div class="dialog">
  <div class="dialog-title"><span>Add Project</span><button class="xbtn" onclick="closeDialog('dlg-project')">x</button></div>
  <div class="dialog-body">
    <p style="margin-top:0">Enter the full path of the project folder. The framework, public directory and dev command are detected automatically.</p>
    <div class="form-row"><label for="proj-path">Folder:</label><input class="input" id="proj-path" placeholder="D:\Code\my-app"></div>
  </div>
  <div class="dialog-foot"><button class="btn default" onclick="addProject()">OK</button><button class="btn" onclick="closeDialog('dlg-project')">Cancel</button></div>
</div></div>

<div class="overlay" id="dlg-host"><div class="dialog">
  <div class="dialog-title"><span id="host-title">Add Hosts Entry</span><button class="xbtn" onclick="closeDialog('dlg-host')">x</button></div>
  <div class="dialog-body">
    <div class="form-row"><label for="host-ip">IP address:</label><input class="input" id="host-ip" value="127.0.0.1"></div>
    <div class="form-row"><label for="host-name">Hostname:</label><input class="input" id="host-name" placeholder="myapp.test"></div>
  </div>
  <div class="dialog-foot"><button class="btn default" onclick="saveHost()">OK</button><button class="btn" onclick="closeDialog('dlg-host')">Cancel</button></div>
</div></div>

<div class="overlay" id="dlg-raw"><div class="dialog wide">
  <div class="dialog-title"><span id="raw-title">Edit</span><button class="xbtn" onclick="closeDialog('dlg-raw')">x</button></div>
  <div class="dialog-body"><textarea class="input" id="raw-text" rows="22" spellcheck="false"></textarea></div>
  <div class="dialog-foot"><button class="btn default" onclick="saveRaw()">Save</button><button class="btn" onclick="closeDialog('dlg-raw')">Cancel</button></div>
</div></div>

<div class="overlay" id="dlg-msg"><div class="dialog">
  <div class="dialog-title"><span id="msg-title">Dotnet</span><button class="xbtn" onclick="closeDialog('dlg-msg')">x</button></div>
  <div class="dialog-body" id="msg-body"></div>
  <div class="dialog-foot" id="msg-foot"></div>
</div></div>

<div class="balloon" id="balloon"><div class="t" id="balloon-t"></div><div id="balloon-m"></div></div>

<script>
  // ---------------------------------------------------------------- helpers
  const $ = (id) => document.getElementById(id);
  const esc = (v) => String(v ?? '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
  const jsArg = (v) => esc(JSON.stringify(String(v ?? '')));
  let balloonTimer = null;

  function notify(msg, title, isError) {
    const b = $('balloon');
    $('balloon-t').textContent = title || (isError ? 'Something went wrong' : 'Dotnet');
    $('balloon-m').textContent = msg;
    b.className = 'balloon show' + (isError ? ' err' : '');
    clearTimeout(balloonTimer);
    balloonTimer = setTimeout(() => b.className = 'balloon', isError ? 7000 : 3500);
    status(msg);
  }
  function status(text) { $('sb-text').textContent = text; }

  async function api(path, opts = {}) {
    const init = { method: opts.method || 'GET', headers: {} };
    if (opts.body !== undefined) { init.method = opts.method || 'POST'; init.headers['Content-Type'] = 'application/json'; init.body = JSON.stringify(opts.body); }
    if (opts.post) init.method = 'POST';
    const res = await fetch(path, init);
    let data = null;
    try { data = await res.json(); } catch (_) {}
    if (!res.ok) throw new Error((data && data.message) || ('HTTP ' + res.status));
    return data;
  }
  async function act(path, okMsg, after) {
    try { const d = await api(path, { post: true }); notify((d && d.message) || okMsg); if (after) after(); }
    catch (e) { notify(e.message, null, true); }
  }

  function openDialog(id) { $(id).classList.add('open'); const f = $(id).querySelector('input,textarea'); if (f) setTimeout(() => f.focus(), 30); }
  function closeDialog(id) { $(id).classList.remove('open'); }
  function message(title, html, buttons) {
    $('msg-title').textContent = title;
    $('msg-body').innerHTML = html;
    const foot = $('msg-foot'); foot.innerHTML = '';
    (buttons || [{ label: 'OK', primary: true }]).forEach(b => {
      const el = document.createElement('button');
      el.className = 'btn' + (b.primary ? ' default' : '');
      el.textContent = b.label;
      el.onclick = () => { closeDialog('dlg-msg'); if (b.run) b.run(); };
      foot.appendChild(el);
    });
    openDialog('dlg-msg');
  }
  const confirmBox = (title, html, label, run) => message(title, html, [{ label, primary: true, run }, { label: 'Cancel' }]);
  document.addEventListener('keydown', e => { if (e.key === 'Escape') document.querySelectorAll('.overlay.open').forEach(o => o.classList.remove('open')); });

  // ---------------------------------------------------------------- navigation
  let page = 'services';
  const titles = { services: 'Services', projects: 'Projects', tools: 'Tools & Versions', php: 'PHP Configuration', hosts: 'Hosts File', diagnostics: 'Diagnostics', logs: 'Event Log', settings: 'Settings' };
  document.querySelectorAll('.nav-item').forEach(b => b.addEventListener('click', () => go(b.dataset.page)));
  function go(p) {
    page = p;
    document.querySelectorAll('.nav-item').forEach(b => b.classList.toggle('active', b.dataset.page === p));
    document.querySelectorAll('.page').forEach(s => s.classList.toggle('active', s.id === 'page-' + p));
    document.title = 'Dotnet - ' + titles[p];
    try { history.replaceState(null, '', '#' + p); } catch (_) {}
    $('content').scrollTop = 0;
    refresh(p);
  }
  function refresh(p) {
    ({ services: loadServices, projects: loadProjects, tools: loadTools, php: loadPhp, hosts: loadHosts,
       diagnostics: loadDiagnostics, logs: loadLogs, settings: loadSettings })[p]();
  }

  // ---------------------------------------------------------------- status bar
  async function loadStatus() {
    try {
      const s = await api('/api/status');
      $('sb-svc').textContent = `Services: ${s.services_running} of ${s.services_total} running`;
      $('sb-led').className = 'led ' + (s.services_running > 0 ? 'on' : 'off');
      $('nav-svc').textContent = `${s.services_running}/${s.services_total}`;
      $('sb-profile').textContent = 'Profile: ' + s.profile;
      $('sb-ver').textContent = 'Dotnet ' + (s.version || '');
      const sel = $('profile');
      const want = /docker/i.test(s.profile) ? 'docker' : 'standalone';
      if (sel.value !== want && document.activeElement !== sel) sel.value = want;
      window.__status = s;
    } catch (_) { $('sb-svc').textContent = 'Engine offline'; $('sb-led').className = 'led warn'; }
  }

  // ---------------------------------------------------------------- services
  async function loadServices() {
    try {
      const list = await api('/api/services');
      $('svc-body').innerHTML = list.map(s => `
        <tr>
          <td><span class="led ${s.is_running ? 'on' : 'off'}"></span>${esc(s.name)}</td>
          <td>${esc(s.type)}</td>
          <td class="mono">${s.port || '-'}</td>
          <td class="mono">${s.pid || '-'}</td>
          <td>${s.is_running ? '<span class="tag active">Running</span>' : '<span class="tag">Stopped</span>'}</td>
          <td class="right"><span class="actions">
            ${s.is_running
              ? `<button class="btn sm" onclick="svc(${jsArg(s.id)},'restart')">Restart</button><button class="btn sm" onclick="svc(${jsArg(s.id)},'stop')">Stop</button>`
              : `<button class="btn sm default" onclick="svc(${jsArg(s.id)},'start')">Start</button>`}
          </span></td>
        </tr>`).join('') || '<tr><td colspan="6" class="empty">No services configured.</td></tr>';
    } catch (e) { $('svc-body').innerHTML = `<tr><td colspan="6" class="empty">${esc(e.message)}</td></tr>`; }
  }
  function svc(id, action) { status(`${action} ${id}...`); act(`/api/services/action?id=${encodeURIComponent(id)}&action=${action}`, 'Done', () => { loadServices(); loadStatus(); }); }
  function startAll() { status('Starting all services...'); act('/api/services/start-all', 'Services started', () => { loadServices(); loadStatus(); }); }
  function stopAll() { status('Stopping all services...'); act('/api/services/stop-all', 'Services stopped', () => { loadServices(); loadStatus(); }); }
  function reloadNginx() { act('/api/nginx/reload', 'Nginx reloaded'); }
  function changeProfile(id) { act(`/api/profile/switch?id=${encodeURIComponent(id)}`, 'Profile switched', loadStatus); }

  // ---------------------------------------------------------------- projects
  async function loadProjects() {
    try {
      const list = await api('/api/projects');
      $('nav-proj').textContent = list.length || '';
      $('proj-body').innerHTML = list.map(p => `
        <tr>
          <td><b>${esc(p.Name)}</b></td>
          <td><span class="tag">${esc(p.Framework)}</span></td>
          <td>${p.NginxHost ? `<span class="mono">${p.SslEnabled ? 'https' : 'http'}://${esc(p.NginxHost)}</span>` : '-'}</td>
          <td class="path" title="${esc(p.Path)}">${esc(p.Path)}</td>
          <td class="right"><span class="actions">
            <button class="btn sm" onclick="launch(${jsArg(p.Id)},'run')">Run</button>
            <button class="btn sm" onclick="launch(${jsArg(p.Id)},'terminal')">Terminal</button>
            <button class="btn sm" onclick="launch(${jsArg(p.Id)},'explorer')">Folder</button>
            <button class="btn sm" onclick="launch(${jsArg(p.Id)},'code')">VS Code</button>
            <button class="btn sm danger" onclick="delProject(${jsArg(p.Id)}, ${jsArg(p.Name)})">Remove</button>
          </span></td>
        </tr>`).join('') || '<tr><td colspan="5" class="empty">No projects yet. Click "Add Project..." to register a folder.</td></tr>';
    } catch (e) { $('proj-body').innerHTML = `<tr><td colspan="5" class="empty">${esc(e.message)}</td></tr>`; }
  }
  function launch(id, action) { act(`/api/projects/launch?id=${encodeURIComponent(id)}&action=${action}`, 'Launched'); }
  function delProject(id, name) { confirmBox('Remove Project', `Remove <b>${esc(name)}</b> from Dotnet? Files on disk are not touched.`, 'Remove', () => act(`/api/projects/delete?id=${encodeURIComponent(id)}`, 'Project removed', loadProjects)); }
  async function addProject() {
    const path = $('proj-path').value.trim();
    if (!path) return;
    try { const p = await api('/api/projects/add', { body: { path } }); closeDialog('dlg-project'); $('proj-path').value = ''; notify(`Project "${p.Name}" registered (${p.Framework}).`); loadProjects(); }
    catch (e) { notify(e.message, null, true); }
  }

  // ---------------------------------------------------------------- tools
  const COLORS = { node: '#3c873a', php: '#777bb4', python: '#3572a5', go: '#00add8', java: '#b07219', bun: '#c89b6d', deno: '#2f3b45', ruby: '#cc342d', rust: '#a4543a', git: '#f05032', composer: '#885630', nginx: '#009639', apache: '#c92037', mysql: '#00758f', mariadb: '#003545', postgres: '#336791', redis: '#d82c20', mongodb: '#4fa94d', mailpit: '#4a7bd0' };
  const ICON = { node: 'JS', php: 'php', python: 'Py', go: 'Go', java: 'Jv', bun: 'Bn', deno: 'De', ruby: 'Rb', rust: 'Rs', git: 'Git', composer: 'Cp', nginx: 'Nx', apache: 'Ap', mysql: 'My', mariadb: 'Ma', postgres: 'Pg', redis: 'Rd', mongodb: 'Mg', mailpit: 'Mp' };
  const icon = (id, cls) => `<span class="ico ${cls || ''}" style="background:${COLORS[id] || '#6b7b8c'}">${esc(ICON[id] || id.slice(0, 2))}</span>`;
  let tools = [], selectedTool = null, versionsCache = {}, jobs = [], jobTimer = null;

  async function loadTools() {
    try {
      tools = await api('/api/tools');
      $('nav-tools').textContent = tools.filter(t => t.installs.length).length || '';
      if (!selectedTool && tools.length) selectedTool = tools[0].id;
      renderToolList();
      renderToolDetail();
    } catch (e) { $('tool-list').innerHTML = `<div class="empty">${esc(e.message)}</div>`; }
  }
  function renderToolList() {
    const q = $('tool-filter').value.trim().toLowerCase();
    const all = $('tool-show-all').checked;
    const list = tools.filter(t => (all || t.installs.length) && (!q || t.display_name.toLowerCase().includes(q) || t.id.includes(q)));
    $('tool-list').innerHTML = list.map(t => `
      <div class="toolrow ${t.id === selectedTool ? 'active' : ''} ${t.installs.length ? '' : 'muted'}" onclick="selectTool(${jsArg(t.id)})">
        ${icon(t.id)}
        <div class="meta"><div class="name">${esc(t.display_name)}</div>
          <div class="ver">${t.active_version ? 'v' + esc(t.active_version) + (t.installs.length > 1 ? ` &middot; ${t.installs.length} versions` : '') : (t.installable ? 'Not installed' : 'Not found')}</div></div>
        ${t.shadowed_by ? '<span class="led warn" title="Another install wins in the system PATH"></span>' : ''}
      </div>`).join('') || '<div class="empty">No tools match.</div>';
  }
  function selectTool(id) { selectedTool = id; renderToolList(); renderToolDetail(); }

  function renderToolDetail() {
    const t = tools.find(x => x.id === selectedTool);
    if (!t) { $('tool-detail').innerHTML = '<div class="empty">Select a tool on the left.</div>'; return; }
    const installs = t.installs.map(i => `
      <tr>
        <td>${i.is_active ? '<span class="led on"></span>' : '<span class="led off"></span>'}<b>${esc(i.version)}</b> ${i.is_active ? '<span class="tag active">Active</span>' : ''}</td>
        <td><span class="tag">${esc(i.source || 'system')}</span></td>
        <td class="path" title="${esc(i.path)}">${esc(i.path)}</td>
        <td class="right"><span class="actions">
          ${i.is_active ? '' : `<button class="btn sm default" onclick="useVersion(${jsArg(t.id)}, ${jsArg(i.path)}, ${jsArg(i.version)})">Use</button>`}
          ${i.is_managed ? `<button class="btn sm danger" onclick="uninstallVersion(${jsArg(t.id)}, ${jsArg(i.path)}, ${jsArg(i.version)})">Uninstall</button>` : ''}
        </span></td>
      </tr>`).join('') || '<tr><td colspan="4" class="empty">Not installed on this PC.</td></tr>';

    $('tool-detail').innerHTML = `
      <div class="tool-head">${icon(t.id)}<div><h2>${esc(t.display_name)}</h2>
        <div class="sub">${esc(t.category)}${t.homepage ? ` &middot; <span class="mono">${esc(t.homepage)}</span>` : ''}</div></div></div>
      ${t.shadowed_by ? `<div class="infobar"><span class="led warn"></span><div><b>Another install takes priority in regular terminals.</b><br>
        <span class="mono">${esc(t.shadowed_by)}</span> comes first in the system PATH. Dotnet terminals always use the active version; remove that entry from the system PATH to make it global.</div></div>` : ''}
      <fieldset class="group"><legend>Installed versions</legend>
        <div class="listview"><table class="lv"><thead><tr><th>Version</th><th>Source</th><th>Location</th><th class="right">Actions</th></tr></thead>
        <tbody>${installs}</tbody></table></div>
      </fieldset>
      <fieldset class="group"><legend>Available downloads</legend>
        <div id="tool-avail">${t.installable ? '<div class="empty">Loading version list...</div>' : '<div class="empty">Dotnet cannot download this tool yet. Install it with its own installer and it will be detected automatically.</div>'}</div>
      </fieldset>`;
    if (t.installable) loadVersions(t.id, false);
  }

  async function loadVersions(id, refresh) {
    if (refresh || !versionsCache[id]) {
      try { versionsCache[id] = await api(`/api/tools/versions?id=${encodeURIComponent(id)}${refresh ? '&refresh=1' : ''}`); }
      catch (e) { if (selectedTool === id) $('tool-avail').innerHTML = `<div class="empty">${esc(e.message)}</div>`; return; }
    }
    if (selectedTool === id) renderAvailable();
  }
  function renderAvailable() {
    const t = tools.find(x => x.id === selectedTool);
    const data = versionsCache[selectedTool];
    const box = $('tool-avail');
    if (!t || !data || !box) return;
    const origin = { live: 'Live list', cache: 'Cached list', 'stale-cache': 'Offline (cached list)', embedded: 'Offline (built-in list)' }[data.origin] || data.origin;
    const rows = data.versions.map(v => {
      const inst = t.installs.find(i => i.version === v.version);
      const job = jobs.find(j => j.tool_id === t.id && j.version === v.version && j.state === 'running');
      let action;
      if (job) action = `<span class="progress"><i style="width:${job.progress.toFixed(0)}%"></i></span> <span class="sub">${esc(job.message)}</span>`;
      else if (inst && inst.is_active) action = '<span class="tag active">Active</span>';
      else if (inst) action = `<button class="btn sm default" onclick="useVersion(${jsArg(t.id)}, ${jsArg(inst.path)}, ${jsArg(v.version)})">Use</button>`;
      else action = `<button class="btn sm" onclick="installVersion(${jsArg(t.id)}, ${jsArg(v.version)}, false)">Download</button><button class="btn sm default" onclick="installVersion(${jsArg(t.id)}, ${jsArg(v.version)}, true)">Download &amp; Use</button>`;
      return `<tr>
        <td><b>${esc(v.version)}</b></td>
        <td>${v.lts ? `<span class="tag lts">${esc(v.channel || 'LTS')}</span>` : esc(v.channel || '')}</td>
        <td>${esc(v.date || '')}</td>
        <td class="right"><span class="actions">${action}</span></td></tr>`;
    }).join('') || '<tr><td colspan="4" class="empty">No versions published.</td></tr>';
    box.innerHTML = `
      <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:6px">
        <span class="sub">${esc(origin)}${data.error ? ' &middot; <span title="' + esc(data.error) + '">network error</span>' : ''}</span>
        <button class="linkbtn" onclick="loadVersions(${jsArg(t.id)}, true)">Refresh list</button>
      </div>
      <div class="listview" style="max-height:360px"><table class="lv"><thead><tr><th>Version</th><th>Channel</th><th>Released</th><th class="right"></th></tr></thead><tbody>${rows}</tbody></table></div>`;
  }

  async function installVersion(id, version, activate) {
    try {
      const job = await api(`/api/tools/install?id=${encodeURIComponent(id)}&version=${encodeURIComponent(version)}&activate=${activate ? 1 : 0}`, { post: true });
      jobs = [job, ...jobs.filter(j => j.id !== job.id)];
      notify(`Downloading ${job.title}...`, 'Download started');
      renderAvailable(); pollJobs();
    } catch (e) { notify(e.message, null, true); }
  }
  async function useVersion(id, path, version) {
    status(`Switching ${id} to ${version}...`);
    try {
      const r = await api('/api/tools/use', { body: { id, path } });
      await loadTools();
      if (r.shadowed_by) message('Version switched', `<p style="margin-top:0"><b>${esc(id)} ${esc(r.version)}</b> is now active for Dotnet and new terminals.</p>
        <div class="infobar"><span class="led warn"></span><div><span class="mono">${esc(r.shadowed_by)}</span> appears earlier in the <b>system</b> PATH, so plain terminals may still pick that one. Use <b>Terminal</b> on the toolbar for the Dotnet scope.</div></div>`);
      else notify(`${id} ${r.version} is now active. Open a new terminal to use it.`, 'Version switched');
    } catch (e) { notify(e.message, null, true); }
  }
  function uninstallVersion(id, path, version) {
    confirmBox('Uninstall', `Delete <b>${esc(id)} ${esc(version)}</b> from<br><span class="mono">${esc(path)}</span>?`, 'Uninstall', async () => {
      try { await api('/api/tools/uninstall', { body: { id, path } }); notify(`${id} ${version} uninstalled.`); loadTools(); }
      catch (e) { notify(e.message, null, true); }
    });
  }
  async function pollJobs() {
    clearTimeout(jobTimer);
    try {
      const prev = jobs;
      jobs = await api('/api/jobs');
      const running = jobs.filter(j => j.state === 'running');
      const finished = jobs.filter(j => j.state !== 'running' && prev.some(p => p.id === j.id && p.state === 'running'));
      finished.forEach(j => notify(j.message, j.state === 'done' ? 'Download complete' : 'Download failed', j.state === 'failed'));
      $('sb-jobs').style.display = running.length ? '' : 'none';
      $('sb-jobs').innerHTML = running.length ? `<span class="progress" style="width:90px;height:12px"><i style="width:${running[0].progress.toFixed(0)}%"></i></span> ${esc(running[0].title)}${running.length > 1 ? ` (+${running.length - 1})` : ''}` : '';
      if (finished.length) await loadTools(); else if (page === 'tools') renderAvailable();
      if (running.length) jobTimer = setTimeout(pollJobs, 800);
    } catch (_) { jobTimer = setTimeout(pollJobs, 3000); }
  }
  async function syncTools(verbose) {
    status('Scanning this PC for tools...');
    try {
      const r = await api('/api/tools/sync', { post: true });
      const parts = [];
      if (r.added.length) parts.push(`${r.added.length} new`);
      if (r.removed.length) parts.push(`${r.removed.length} removed`);
      if (r.updated.length) parts.push(`${r.updated.length} updated`);
      if (verbose) notify(parts.length ? `Sync complete: ${parts.join(', ')} (${r.total} installs).` : `Everything is up to date (${r.total} installs).`, 'Tool sync');
      if (page === 'tools') loadTools(); else if (page === 'settings') loadSettings();
    } catch (e) { notify(e.message, null, true); }
  }
  function openTerminal() { act('/api/env/terminal', 'Terminal opened'); }

  // ---------------------------------------------------------------- PHP
  let phpExt = [];
  function phpTab(t) {
    document.querySelectorAll('.tab').forEach(b => b.classList.toggle('active', b.dataset.ptab === t));
    $('ptab-settings').classList.toggle('active', t === 'settings');
    $('ptab-ext').classList.toggle('active', t === 'ext');
  }
  async function loadPhp() {
    try {
      const i = await api('/api/php/info');
      $('php-status').innerHTML = i.is_installed ? '<span class="led on"></span>Installed' : '<span class="led off"></span>PHP not found';
      $('php-ver').textContent = i.detected_version || '-';
      $('php-dir').textContent = i.php_dir || '-';
      $('php-ini').textContent = i.ini_path || '-';
    } catch (_) {}
    try {
      const items = await api('/api/php/config');
      $('php-settings').innerHTML = items.map(s => `
        <div class="setting"><div class="k mono">${esc(s.key)}</div><p>${esc(s.description)}</p>
          ${s.options && s.options.length
            ? `<select class="select php-set" data-key="${esc(s.key)}">${s.options.map(o => `<option ${o === s.current_value ? 'selected' : ''}>${esc(o)}</option>`).join('')}${s.options.includes(s.current_value) ? '' : `<option selected>${esc(s.current_value)}</option>`}</select>`
            : `<input class="input php-set" data-key="${esc(s.key)}" value="${esc(s.current_value)}">`}
        </div>`).join('');
    } catch (_) {}
    try { phpExt = await api('/api/php/extensions'); $('php-ext-count').textContent = phpExt.length; renderPhpExt(''); } catch (_) {}
  }
  function renderPhpExt(q) {
    q = (q || '').toLowerCase();
    $('php-ext-body').innerHTML = phpExt.filter(e => !q || e.name.toLowerCase().includes(q)).map(e => `
      <tr><td><b>${esc(e.name)}</b></td><td class="mono">${esc(e.file_name)}</td>
        <td>${e.is_enabled ? '<span class="tag active">Enabled</span>' : '<span class="tag">Disabled</span>'}</td>
        <td class="right"><button class="btn sm" onclick="togglePhpExt(${jsArg(e.name)}, ${!e.is_enabled})">${e.is_enabled ? 'Disable' : 'Enable'}</button></td></tr>`).join('')
      || '<tr><td colspan="4" class="empty">No extensions found.</td></tr>';
  }
  function togglePhpExt(name, enable) { act(`/api/php/toggle-extension?name=${encodeURIComponent(name)}&enable=${enable}`, 'Extension updated', loadPhp); }
  function applyPhpPreset(name) { act(`/api/php/preset?name=${name}`, 'Preset applied', loadPhp); }
  async function savePhpSettings() {
    const settings = {};
    document.querySelectorAll('.php-set').forEach(i => settings[i.dataset.key] = i.value);
    try { const d = await api('/api/php/config', { body: { settings } }); notify(d.message || 'Saved'); loadPhp(); } catch (e) { notify(e.message, null, true); }
  }

  // ---------------------------------------------------------------- raw editors
  let rawTarget = null;
  async function openRaw(title, url) {
    try { const d = await api(url); rawTarget = url; $('raw-title').textContent = title; $('raw-text').value = d.content || ''; openDialog('dlg-raw'); }
    catch (e) { notify(e.message, null, true); }
  }
  const openRawIni = () => openRaw('Edit php.ini', '/api/php/ini');
  const openRawHosts = () => openRaw('Edit hosts file', '/api/hosts/raw');
  async function saveRaw() {
    try { const d = await api(rawTarget, { body: { content: $('raw-text').value } }); closeDialog('dlg-raw'); notify(d.message || 'Saved'); refresh(page); }
    catch (e) { notify(e.message, null, true); }
  }

  // ---------------------------------------------------------------- hosts
  async function loadHosts() {
    try {
      const list = await api('/api/hosts');
      $('hosts-body').innerHTML = list.map(h => `
        <tr><td class="mono">${esc(h.ip)}</td><td><b>${esc(h.hostname)}</b></td>
          <td>${h.is_enabled ? '<span class="tag active">Enabled</span>' : '<span class="tag">Disabled</span>'}</td>
          <td>${h.is_managed ? 'Dotnet' : 'System'}</td>
          <td class="right"><span class="actions">
            <button class="btn sm" onclick="toggleHost(${jsArg(h.hostname)}, ${!h.is_enabled})">${h.is_enabled ? 'Disable' : 'Enable'}</button>
            <button class="btn sm" onclick="openHostDialog(${jsArg(h.ip)}, ${jsArg(h.hostname)})">Edit</button>
            <button class="btn sm danger" onclick="deleteHost(${jsArg(h.hostname)})">Delete</button>
          </span></td></tr>`).join('') || '<tr><td colspan="5" class="empty">No entries.</td></tr>';
    } catch (e) { $('hosts-body').innerHTML = `<tr><td colspan="5" class="empty">${esc(e.message)}</td></tr>`; }
  }
  function openHostDialog(ip, host) {
    $('host-title').textContent = host ? 'Edit Hosts Entry' : 'Add Hosts Entry';
    $('host-ip').value = ip || '127.0.0.1'; $('host-name').value = host || '';
    openDialog('dlg-host');
  }
  async function saveHost() {
    try { const d = await api('/api/hosts/add', { body: { ip: $('host-ip').value.trim(), hostname: $('host-name').value.trim() } }); closeDialog('dlg-host'); notify(d.message); loadHosts(); }
    catch (e) { notify(e.message, null, true); }
  }
  function toggleHost(h, en) { act(`/api/hosts/toggle?hostname=${encodeURIComponent(h)}&enable=${en}`, 'Updated', loadHosts); }
  function deleteHost(h) { confirmBox('Delete Entry', `Delete hosts entry <b>${esc(h)}</b>?`, 'Delete', () => act(`/api/hosts/delete?hostname=${encodeURIComponent(h)}`, 'Deleted', loadHosts)); }

  // ---------------------------------------------------------------- diagnostics
  async function loadDiagnostics() {
    try {
      const ports = await api('/api/ports');
      $('ports-body').innerHTML = ports.slice(0, 200).map(p => `<tr><td class="mono">${p.port}</td><td class="mono">${p.owning_pid}</td><td class="mono">${esc(p.local_addr)}</td></tr>`).join('') || '<tr><td colspan="3" class="empty">No listeners.</td></tr>';
    } catch (e) { $('ports-body').innerHTML = `<tr><td colspan="3" class="empty">${esc(e.message)}</td></tr>`; }
    try {
      const sh = await api('/api/shadow');
      $('shadow-body').innerHTML = sh.map(s => `<tr><td><b>${esc(s.binary_name)}</b></td><td class="path" title="${esc(s.user_path_location)}">${esc(s.user_path_location || '-')}</td><td class="path" title="${esc(s.system_path_location)}">${esc(s.system_path_location || '-')}</td>
        <td>${s.is_shadowed ? '<span class="tag warn">Conflict</span>' : '<span class="tag active">OK</span>'}</td></tr>`).join('') || '<tr><td colspan="4" class="empty">No conflicts.</td></tr>';
    } catch (e) { $('shadow-body').innerHTML = `<tr><td colspan="4" class="empty">${esc(e.message)}</td></tr>`; }
  }

  // ---------------------------------------------------------------- logs
  async function loadLogs() {
    try {
      const logs = await api('/api/logs');
      const box = $('log-box');
      const atBottom = box.scrollTop + box.clientHeight >= box.scrollHeight - 8;
      box.innerHTML = logs.map(l => {
        const cls = /fail|error|not found/i.test(l) ? 'l-err' : /warn|conflict/i.test(l) ? 'l-warn' : /succe|started|installed|switched|complete/i.test(l) ? 'l-ok' : /^\[[^\]]+\] \[/.test(l) ? 'l-info' : '';
        return `<div class="${cls}">${esc(l)}</div>`;
      }).join('') || '<div class="empty">No events recorded yet.</div>';
      if (atBottom) box.scrollTop = box.scrollHeight;
    } catch (_) {}
  }
  function clearLogs() { act('/api/logs/clear', 'Log cleared', loadLogs); }

  // ---------------------------------------------------------------- settings
  async function loadSettings() {
    try { const a = await api('/api/autostart'); $('autostart').checked = !!a.enabled; } catch (_) {}
    try {
      const env = await api('/api/env');
      $('env-info').innerHTML = `<dt>cmd.exe</dt><dd class="mono">call "${esc(env.cmd_script)}"</dd><dt>PowerShell</dt><dd class="mono">. "${esc(env.ps1_script)}"</dd>`;
      $('env-body').innerHTML = env.entries.map(e => `<tr><td>${esc(e.tool_id)}</td><td>${esc(e.version)}</td><td class="path mono" title="${esc(e.dirs.join(';'))}">${esc(e.dirs.join(';'))}</td></tr>`).join('') || '<tr><td colspan="3" class="empty">No active tools.</td></tr>';
    } catch (_) {}
    const s = window.__status || {};
    $('about-ver').textContent = s.version || '-';
    $('about-data').textContent = s.data_dir || '-';
    $('about-elev').textContent = s.elevated ? 'Administrator (no UAC prompts for services and hosts)' : 'Standard user';
    $('about-api').textContent = location.origin;
  }
  let pendingUpdate = null;
  async function checkUpdate() {
    const txt = $('upd-text'), btn = $('upd-check');
    btn.disabled = true; txt.textContent = 'Checking for updates...';
    $('upd-install').style.display = 'none'; pendingUpdate = null;
    try {
      const u = await api('/api/update/check');
      if (u.relation === 'newer') {
        pendingUpdate = u;
        txt.textContent = `Version ${u.tag} is available (you have v${u.current}).`;
        $('upd-install').textContent = 'Install ' + u.tag;
        $('upd-install').style.display = '';
      } else {
        txt.textContent = `You are up to date (v${u.current}).`;
      }
    } catch (e) { txt.textContent = e.message; }
    btn.disabled = false;
  }
  async function installUpdate() {
    if (!pendingUpdate) return;
    const btn = $('upd-install'), txt = $('upd-text');
    btn.disabled = true; $('upd-check').disabled = true;
    txt.textContent = `Downloading and installing ${pendingUpdate.tag}... Dotnet will restart when done.`;
    try {
      const d = await api('/api/update/apply', { post: true });
      txt.textContent = d.message;
    } catch (e) {
      txt.textContent = e.message; btn.disabled = false; $('upd-check').disabled = false;
    }
  }
  function setAutostart(on) { act(`/api/autostart?enable=${on}`, on ? 'Autostart enabled' : 'Autostart disabled'); }

  // ---------------------------------------------------------------- boot
  const startPage = (location.hash || '').slice(1);
  loadStatus().then(() => go(titles[startPage] ? startPage : 'services'));
  pollJobs();
  setInterval(loadStatus, 5000);
  setInterval(() => { if (page === 'services') loadServices(); else if (page === 'logs') loadLogs(); }, 4000);
</script>
</body>
</html>
"##;
