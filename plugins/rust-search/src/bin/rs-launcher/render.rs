use crate::*;

/// What the card shows, snapshotted for one paint.
pub(crate) fn view(s: &St) -> View {
    let k = look();
    View {
        scale: s.scale,
        fonts: s.fonts,
        text: s.text.clone(),
        rows: s.results.iter().enumerate().skip(s.top).take(drives::rows(s)).map(|(i, p)| {
            let (a, mut b) = if s.run { run_labels(p, s.run_src.get(i).copied()) } else { labels(p) };
            if !s.run && winrust_common::search::is_pinned(&s.pins, p) {
                b = format!("{}  \u{00B7}  {b}", winrust_common::t!("Закреплено", "Pinned", ar: "المثبتة", ja: "ピン留め済み", pt: "Fixado", zh: "已置顶", es: "Fijado", de: "Angeheftet", fr: "Épinglé", tr: "Sabitlendi", tw: "已置頂", ko: "고정됨", uk: "Закріплено", pl: "Przypięte"));
            }
            (a, b, s.icons.get(p).copied().unwrap_or(0), quick::split(p).map_or(String::new(), |q| q.2.to_string()))
        }).collect(),
        total: s.results.len(),
        top: s.top,
        sel: s.sel.saturating_sub(s.top),
        notice: drives::notice(s),
        sel_f: s.sel_f,
        caret: s.caret,
        cursor: s.cursor(),
        range: s.range(),
        offset: s.edit.offset,
        composing: s.edit.composing.as_ref().map_or(0..0, |c| c.shown.clone()),
        history: if s.run || !k.show_recent { Vec::new() } else { s.edit.history.clone() },
        renaming: s.rename.is_some(),
        purge: purge_view(s),
        run: s.run,
        recent: s.recent,
        clock: if k.show_clock && s.text.is_empty() { clock_text(k.clock_format.as_deref()) } else { String::new() },
    }
}

pub(crate) unsafe fn paint(h: HWND) {
    ensure_icons(h);
    let v = st(|s| view(s));
    buffered(h, |dc, w, hgt| draw(dc, w, hgt, &v));
}

/// `WM_PAINT` through a back buffer: nothing half drawn is seen.
pub(crate) unsafe fn buffered(h: HWND, draw: impl FnOnce(HDC, i32, i32)) {
    let mut ps: PAINTSTRUCT = zeroed();
    let dc = BeginPaint(h, &mut ps);
    let mut rc: RECT = zeroed();
    GetClientRect(h, &mut rc);
    let (w, hgt) = (rc.right, rc.bottom);
    let mem = FRAME.with(|f| f.get(dc, w, hgt));
    if mem.is_null() {
        EndPaint(h, &ps);
        return;
    }
    draw(mem, w, hgt);
    FRAME.with(|f| f.show(dc, &rc));
    EndPaint(h, &ps);
}

// The card animates its height and selection: reuse one offscreen picture, for the menu's window too, instead of making a window-sized
// bitmap for every frame of a fade or a glide.
thread_local!(static FRAME: winrust_common::backbuf::BackBuffer = const { winrust_common::backbuf::BackBuffer::new() });

pub(crate) unsafe fn fill(dc: HDC, l: i32, t: i32, r: i32, b: i32, c: Rgb) {
    let br = CreateSolidBrush(rgb(c));
    FillRect(dc, &RECT { left: l, top: t, right: r, bottom: b }, br);
    DeleteObject(br);
}

/// A rounded rectangle in the WinRust style (the store windows).
pub(crate) unsafe fn round_rect(g: *mut GpGraphics, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb) {
    shape(g, x, y, w, h, if style().square() { 0.5 } else { r }, c); // a hair of a radius: zero-size arcs would drop the whole shape
}

pub(crate) unsafe fn shape(g: *mut GpGraphics, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb) {
    let mut path: *mut GpPath = null_mut();
    GdipCreatePath(FillModeAlternate, &mut path);
    let d = r * 2.0;
    GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);
    let mut b: *mut GpSolidFill = null_mut();
    GdipCreateSolidFill(argb(c), &mut b);
    GdipFillPath(g, b as *mut GpBrush, path);
    GdipDeleteBrush(b as *mut GpBrush);
    GdipDeletePath(path);
}

pub(crate) unsafe fn text(dc: HDC, font: isize, c: Rgb, mut r: RECT, s: &str, flags: u32) {
    let color = rgb(c); // COLORREF 0x00BBGGRR, the convention dwrite::draw_text expects
    let old = SelectObject(dc, font as _);
    SetTextColor(dc, color);
    if flags & DT_PATH_ELLIPSIS == 0 {
        // DirectWrite rasterises CJK variable fonts (Noto Serif SC VF) with proper AA and weight;
        // draw_text falls back to GDI DrawTextW itself if Direct2D/DirectWrite is unavailable.
        winrust_common::dwrite::draw_text(dc, s, r, color, flags | DT_NOPREFIX);
    } else {
        // DT_PATH_ELLIPSIS is a GDI-only flag: keep the original DrawTextW path for those lines.
        let w: Vec<u16> = s.encode_utf16().collect();
        DrawTextW(dc, w.as_ptr(), w.len() as i32, &mut r, flags | DT_NOPREFIX);
    }
    SelectObject(dc, old);
}

pub(crate) unsafe fn draw(dc: HDC, w: i32, hgt: i32, v: &View) {
    let (s, k) = (v.scale, look());
    let p = |x: i32| (x as f32 * s).round() as i32;
    SetBkMode(dc, TRANSPARENT as i32);
    fill(dc, 0, 0, w, hgt, k.bg);

    let top = if v.history.is_empty() { 0 } else { p(editor::HISTORY_H) };
    let (rows_top, row_h) = (top + p(k.rows_top()), k.row_h as f32 * s);
    let nrows = v.rows.len();

    // anti-aliased shapes first, then text on top
    let mut g: *mut GpGraphics = null_mut();
    GdipCreateFromHDC(dc, &mut g);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    if k.show_border {
        let r = k.radius() as f32 * s;
        shape(g, 0., 0., w as f32, hgt as f32, k.round(r), k.outline);
        shape(g, 1., 1., (w - 2) as f32, (hgt - 2) as f32, k.round((r - 1.).max(1.)), k.bg);
    }
    for i in 0..v.history.len() {
        let rc = chip(i, v.history.len(), s);
        shape(g, rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32, k.round(12. * s), k.selected);
    }
    if nrows > 0 && v.purge.is_none() {
        let y = rows_top as f32 + v.sel_f * row_h;
        let gap = k.row_gap as f32 * s;
        shape(g, p(k.row_left) as f32, y + gap / 2.0, (w - p(k.row_left) - p(k.row_right)) as f32, row_h - gap, k.round(k.row_radius as f32 * s), k.selected);
        if k.show_marker {
            shape(g, p(k.row_left + 4) as f32, y + row_h / 2.0 - 10.0 * s, 3.0 * s, 20.0 * s, k.round(1.5 * s), k.accent);
        }
        if k.show_scrollbar && v.total > nrows {
            let track = nrows as f32 * row_h;
            let len = (track * nrows as f32 / v.total as f32).max(16.0 * s);
            let at = (track - len) * v.top as f32 / (v.total - nrows) as f32;
            shape(g, w as f32 - (k.row_right as f32 / 2.0 + 1.5) * s, rows_top as f32 + at, 3.0 * s, len, k.round(1.5 * s), k.scrollbar);
        }
    }
    if let Some((r, _)) = &v.notice {
        shape(g, r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32, k.round(8.0 * s), k.selected);
    }
    GdipDeleteGraphics(g);
    if let Some((r, label)) = &v.notice {
        text(dc, v.fonts[F_PATH], k.text, RECT { left: r.left + p(16), right: r.right - p(16), ..*r }, label, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    }

    // input row
    for (i, item) in v.history.iter().enumerate() {
        let mut rc = chip(i, v.history.len(), s);
        InflateRect(&mut rc, -p(8), 0);
        text(dc, v.fonts[F_PATH], k.text, rc, item, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    }
    let mid = top + p(k.input_h) / 2;
    let half = |extra: i32| p(k.input_size / 2 + extra); // of the text, its selection and the caret, around `mid`
    if k.show_magnifier {
        let (glyph, gc) = if v.run { ("\u{E756}", k.accent) } else { ("\u{E721}", k.dim) }; // Run mode: a prompt, not a magnifier
        text(dc, v.fonts[F_ICON], gc, RECT { left: p(22), top: mid - p(14), right: p(52), bottom: mid + p(14) }, glyph, DT_SINGLELINE | DT_VCENTER);
    }
    let mut area = RECT { left: p(k.input_left), top: mid - half(7), right: w - p(k.input_right), bottom: mid + half(7) };
    if !v.clock.is_empty() {
        text(dc, v.fonts[F_INPUT], k.clock, area, &v.clock, DT_SINGLELINE | DT_VCENTER | DT_RIGHT);
        let units: Vec<u16> = v.clock.encode_utf16().collect();
        area.right -= editor::positions(dc, v.fonts[F_INPUT], &units)[units.len()] + p(12);
    }
    let shown = String::from_utf16_lossy(&v.text);
    if v.text.is_empty() {
        let hint = if let Some(own) = k.placeholder_text.as_deref().filter(|_| !v.run) { own } else if v.run { winrust_common::t!("Программа, папка, документ или сайт", "Type a program, folder, document or website", ja: "プログラム、フォルダー、ドキュメント、Web サイトを入力", pt: "Digite um programa, pasta, documento ou site", zh: "键入程序、文件夹、文档或网站", es: "Escribe un programa, carpeta, documento o sitio web", de: "Programm, Ordner, Dokument oder Website eingeben", fr: "Saisissez le nom d’un programme, dossier, document ou site web", tr: "Program, klasör, belge veya web sitesi yaz", tw: "輸入程式、資料夾、文件或網站", ko: "프로그램, 폴더, 문서 또는 웹사이트 입력", uk: "Програма, тека, документ або сайт", ar: "اكتب برنامجًا أو مجلدًا أو مستندًا أو موقعًا إلكترونيًا", pl: "Wpisz program, folder, dokument lub stronę") } else { winrust_common::t!("Файлы, приложения, команды  ·  mods — магазин модов", "Files, apps, commands  ·  mods opens the mod store", ja: "ファイル、アプリ、コマンド  ·  mods で MOD ストア", pt: "Arquivos, apps, comandos  ·  mods abre a loja de mods", zh: "文件、应用、命令  ·  输入 mods 打开模组商店", es: "Archivos, apps, comandos  ·  «mods» abre la tienda de mods", de: "Dateien, Apps, Befehle  ·  mods öffnet den Mod-Store", fr: "Fichiers, applications, commandes · « mods » ouvre la boutique de mods", tr: "Dosyalar, uygulamalar, komutlar · mod mağazası için mods yazın", tw: "檔案、應用程式、命令  ·  輸入 mods 開啟模組商店", ko: "파일, 앱, 명령어 · mods 입력 시 모드 스토어 열기", uk: "Файли, програми, команди  ·  mods — магазин модів", ar: "الملفات والتطبيقات والأوامر  ·  يفتح mods متجر الإضافات", pl: "Pliki, aplikacje, polecenia  ·  mods otwiera sklep z modami") };
        text(dc, v.fonts[F_INPUT], k.placeholder, area, hint, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    } else {
        let widths = editor::positions(dc, v.fonts[F_INPUT], &v.text);
        let saved = SaveDC(dc);
        IntersectClipRect(dc, area.left, area.top, area.right, area.bottom);
        let origin = area.left - v.offset;
        if !v.range.is_empty() {
            fill(
                dc,
                origin + widths[v.range.start],
                mid - half(3),
                origin + widths[v.range.end],
                mid + half(3),
                k.marked,
            );
        }
        // BindDC does not reliably honour GDI IntersectClipRect, so clip to `area` explicitly
        // when the scrolled input starts left of the visible field.
        let old_font = SelectObject(dc, v.fonts[F_INPUT] as _);
        let _ = winrust_common::dwrite::draw_text_clipped(
            dc,
            &shown,
            RECT { left: origin, ..area },
            area,
            rgb(k.input),
            DT_SINGLELINE | DT_VCENTER | DT_NOCLIP | DT_NOPREFIX,
        );
        SelectObject(dc, old_font);
        if !v.run && !v.renaming {
            let count = completion(&shown);
            if count > 0 {
                text(dc, v.fonts[F_INPUT], k.placeholder, RECT { left: origin + widths[v.text.len()] + p(4), ..area }, &")".repeat(count), DT_SINGLELINE | DT_VCENTER);
            }
        }
        if !v.composing.is_empty() {
            fill(dc, origin + widths[v.composing.start], mid + p(14), origin + widths[v.composing.end], mid + p(15), k.input); // underlined until confirmed
        }
        let at = origin + widths[v.cursor];
        if v.caret && v.range.is_empty() {
            fill(dc, at, mid - half(2), at + p(2), mid + half(2), k.caret);
        }
        RestoreDC(dc, saved);
    }
    if v.text.is_empty() && v.caret {
        fill(dc, area.left, mid - half(2), area.left + p(2), mid + half(2), k.caret);
    }

    if k.show_divider && (!v.text.is_empty() || v.purge.is_some() || nrows > 0) {
        fill(dc, p(14), top + p(k.input_h) - 1, w - p(14), top + p(k.input_h), k.divider);
    }
    if let Some(pv) = &v.purge {
        return draw_purge(dc, w, v, pv);
    }
    if nrows == 0 {
        if !v.text.is_empty() {
            text(dc, v.fonts[F_NAME], k.dim, RECT { left: 0, top: rows_top, right: w, bottom: rows_top + row_h as i32 }, winrust_common::t!("Нет результатов", "No results", ar: "لا توجد نتائج", ja: "結果なし", pt: "Nada encontrado", zh: "无结果", es: "Sin resultados", de: "Keine Ergebnisse", fr: "Aucun résultat", tr: "Sonuç yok", tw: "無結果", ko: "검색 결과가 없습니다", uk: "Немає результатів", pl: "Brak wyników"), DT_SINGLELINE | DT_VCENTER | DT_CENTER);
        }
        return;
    }

    for (i, (name, sub, icon, glyph)) in v.rows.iter().enumerate() {
        let y0 = rows_top + (i as f32 * row_h) as i32;
        let (isz, left, hot) = (p(k.icon), p(k.icon_left), (i == v.sel) as usize);
        if !glyph.is_empty() {
            text(dc, v.fonts[F_ICON], k.glyph[hot], RECT { left, top: y0, right: left + isz, bottom: y0 + row_h as i32 }, glyph, DT_SINGLELINE | DT_VCENTER | DT_CENTER);
        } else if *icon != 0 {
            DrawIconEx(dc, left, y0 + (row_h as i32 - isz) / 2, *icon as _, isz, isz, 0, null_mut(), DI_NORMAL);
        }
        let ((a, b, c), left, right) = (k.lines(), p(k.text_left), w - p(k.row_right + 14));
        text(dc, v.fonts[F_NAME], k.title[hot], RECT { left, top: y0 + p(a), right, bottom: y0 + p(b) }, name, DT_SINGLELINE | DT_END_ELLIPSIS);
        text(dc, v.fonts[F_PATH], k.subtitle[hot], RECT { left, top: y0 + p(b), right, bottom: y0 + p(c) }, sub, DT_SINGLELINE | DT_END_ELLIPSIS);
    }
    if k.show_hints {
        draw_hints(dc, w, v, rows_top + (nrows as f32 * row_h) as i32);
    }
}

/// The line of keys under the rows.
unsafe fn draw_hints(dc: HDC, w: i32, v: &View, foot_y: i32) {
    let k = look();
    let p = |x: i32| (x as f32 * v.scale).round() as i32;
    let more = if v.total > v.rows.len() { format!("   \u{2022}   {}", if v.recent { items_text(v.total) } else { results_text(v.total) }) } else { String::new() };
    text(
        dc,
        v.fonts[F_HINT],
        k.hint,
        RECT { left: p(k.icon_left), top: foot_y + p(4), right: w - p(k.row_right + 14), bottom: foot_y + p(FOOT_H) },
        &if v.run {
            winrust_common::t!("\u{21B5} выполнить     Ctrl+Shift+\u{21B5} от администратора     Tab дополнить     Esc закрыть", "\u{21B5} run     Ctrl+Shift+\u{21B5} as administrator     Tab complete     Esc close", ar: "↵ تشغيل     Ctrl+Shift+↵ كمسؤول     Tab إكمال     Esc إغلاق", ja: "\u{21B5} 実行     Ctrl+Shift+\u{21B5} 管理者として実行     Tab 補完     Esc 閉じる", pt: "\u{21B5} executar     Ctrl+Shift+\u{21B5} como administrador     Tab completar     Esc fechar", zh: "↵ 运行     Ctrl+Shift+↵ 以管理员身份运行     Tab 补全     Esc 关闭", es: "\u{21B5} ejecutar     Ctrl+Shift+\u{21B5} como administrador     Tab completar     Esc cerrar", de: "↵ ausführen     Strg+Umschalt+↵ als Administrator     Tab vervollständigen     Esc schließen", fr: "↵ exécuter     Ctrl+Shift+↵ en tant qu’administrateur     Tab compléter     Esc fermer", tr: "↵ çalıştır     Ctrl+Shift+↵ yönetici olarak     Tab tamamla     Esc kapat", tw: "↵ 執行     Ctrl+Shift+↵ 以系統管理員身分執行     Tab 自動完成     Esc 關閉", uk: "\u{21B5} виконати     Ctrl+Shift+\u{21B5} від адміністратора     Tab доповнити     Esc закрити", pl: "\u{21B5} uruchom     Ctrl+Shift+\u{21B5} jako administrator     Tab uzupełnij     Esc zamknij").to_string()
        } else if v.renaming {
            winrust_common::t!("Новое имя     ↵ переименовать     Esc отмена", "Type the new name     \u{21B5} rename     Esc cancel", ar: "اكتب الاسم الجديد     ↵ إعادة التسمية     Esc إلغاء", ja: "新しい名前     ↵ 名前の変更     Esc キャンセル", pt: "Novo nome     ↵ renomear     Esc cancelar", zh: "新名称     ↵ 重命名     Esc 取消", es: "Escribe el nombre nuevo     \u{21B5} cambiar nombre     Esc cancelar", de: "Neuen Namen eingeben     ↵ umbenennen     Esc abbrechen", fr: "Saisissez le nouveau nom     ↵ renommer     Esc annuler", tr: "Yeni adı yaz     ↵ yeniden adlandır     Esc iptal", tw: "輸入新名稱     ↵ 重新命名     Esc 取消", uk: "Введіть нову назву     \u{21B5} перейменувати     Esc скасувати", pl: "Wpisz nową nazwę     \u{21B5} zmień nazwę     Esc anuluj").to_string()
        } else {
            let hint = search_hint(
                winrust_common::shortcuts::get(winrust_common::shortcuts::Action::SearchUp),
                winrust_common::shortcuts::get(winrust_common::shortcuts::Action::SearchDown),
                winrust_common::shortcuts::get(winrust_common::shortcuts::Action::SearchMenu),
                &more,
            );
            if v.recent {
                format!("{}   \u{00B7}   {hint}", winrust_common::t!("Недавние", "Recent", ar: "الأخيرة", ja: "最近", pt: "Recentes", zh: "最近打开", es: "Recientes", de: "Zuletzt geöffnet", fr: "Récents", tr: "Son kullanılanlar", tw: "最近開啟", ko: "최근 항목", uk: "Нещодавні", pl: "Ostatnie"))
            } else {
                hint
            }
        },
        DT_SINGLELINE | DT_VCENTER,
    );
}

/// Footer hint in Search mode: the configurable up/down and context-menu keys, plus the result count.
pub(crate) fn search_hint(up: winrust_common::shortcuts::Shortcut, down: winrust_common::shortcuts::Shortcut, menu: winrust_common::shortcuts::Shortcut, more: &str) -> String {
    winrust_common::tf!(
        "{}/{} выбор     \u{21B5} открыть     Ctrl+\u{21B5} папка     {} меню     Esc закрыть{}",
        "{}/{} select     \u{21B5} open     Ctrl+\u{21B5} folder     {} menu     Esc close{}",
        ar: "{}/{} تحديد     ↵ فتح     Ctrl+↵ مجلد     {} للقائمة     Esc إغلاق{}",
        ja: "{}/{} 選択     \u{21B5} 開く     Ctrl+\u{21B5} フォルダー     {} メニュー     Esc 閉じる{}",
        pt: "{}/{} selecionar     \u{21B5} abrir     Ctrl+\u{21B5} pasta     {} menu     Esc fechar{}",
        zh: "{}/{} 选择     \u{21B5} 打开     Ctrl+\u{21B5} 文件夹     {} 菜单     Esc 关闭{}",
        es: "{}/{} seleccionar     \u{21B5} abrir     Ctrl+\u{21B5} carpeta     {} menú     Esc cerrar{}",
        de: "{}/{} auswählen     ↵ öffnen     Strg+↵ Ordner     {} Menü     Esc schließen{}",
        fr: "{}/{} sélectionner     ↵ ouvrir     Ctrl+↵ dossier     menu {}     Esc fermer{}",
        tr: "{}/{} seç     ↵ aç     Ctrl+↵ klasör     {} menüsü     Esc kapat{}",
        tw: "{}/{} 選擇     \u{21B5} 開啟     Ctrl+\u{21B5} 資料夾     {} 選單     Esc 關閉{}",
        uk: "{}/{} вибір     \u{21B5} відкрити     Ctrl+\u{21B5} тека     {} меню     Esc закрити{}",
        pl: "{}/{} wybierz     \u{21B5} otwórz     Ctrl+\u{21B5} folder     {} menu     Esc zamknij{}",
        up.display(),
        down.display(),
        menu.display(),
        more
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use winrust_common::shortcuts::{Action, MOD_ALT, NONE, Shortcut, defaults};

    #[test]
    fn footer_hint_shows_configured_nav_shortcuts() {
        let t = defaults();
        let hint = search_hint(t[Action::SearchUp as usize], t[Action::SearchDown as usize], t[Action::SearchMenu as usize], "");
        assert!(hint.contains("Ctrl+K/Ctrl+J"), "{hint}");
        assert!(hint.contains("Shift+Enter"), "{hint}");
        let up = Shortcut::new(MOD_ALT, 0x57);
        let down = NONE;
        let menu = Shortcut::new(0, 0x7B); // F12
        let hint = search_hint(up, down, menu, "   •   12");
        assert!(hint.contains("Alt+W"), "{hint}");
        assert!(hint.contains("F12"), "{hint}");
        assert!(hint.contains("12"), "{hint}");
        assert!(!hint.contains("Ctrl+K/Ctrl+J"), "the old defaults must not show after a remap: {hint}");
        assert!(!hint.contains("Shift+Enter"), "{hint}");
    }
}
