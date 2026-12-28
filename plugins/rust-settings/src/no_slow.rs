//! "Never slow these apps" on the Power & storage page: the user's own list of programs that topbar's Game profile and
//! "Quiet background programs" leave at full speed. The file and its rules: `winrust_common::never_slow`.

use super::*;
use winrust_common::never_slow as ns;

/// Nothing without the topbar: only it slows programs down.
pub(super) fn rows() -> Vec<Row> {
    if topbar_installed() { rows_for(&ns::list()) } else { vec![] }
}

fn rows_for(list: &[String]) -> Vec<Row> {
    let add = Row::Item(t!("Добавить программу…", "Add app…", ar: "إضافة تطبيق…", ja: "アプリを追加…", pt: "Adicionar app…", zh: "添加应用…", cs: "Přidat aplikaci…", es: "Añadir aplicación…", de: "App hinzufügen …", fr: "Ajouter une application…", tr: "Uygulama ekle…", tw: "新增應用程式…", ko: "앱 추가…", uk: "Додати програму…").into(), String::new(), Cmd::AddNoSlow);
    let hint = t!("Для игрового профиля и «Умного фона» в диспетчере задач", "For Task Manager's Game profile and Quiet background programs", ar: "لملف تعريف الألعاب والبرامج الخلفية الهادئة في إدارة المهام", ja: "タスク マネージャーのゲーム プロファイルとバックグラウンド抑制が対象", pt: "Para o perfil de jogo e os programas discretos do Gerenciador de Tarefas", zh: "适用于任务管理器的游戏配置和“安静的后台程序”", cs: "Pro herní profil a tiché programy na pozadí ve Správci úloh", es: "Para el perfil de juego y los programas discretos del Administrador de tareas", de: "Für Spielprofil und ruhige Hintergrundprogramme im Task-Manager", fr: "Pour le profil de jeu et les programmes discrets du Gestionnaire des tâches", tr: "Görev Yöneticisi'ndeki oyun profili ve sessiz arka plan programları için", tw: "適用於工作管理員的遊戲設定檔與「安靜的背景程式」", ko: "작업 관리자의 게임 프로필과 조용한 백그라운드 프로그램에 적용", uk: "Для ігрового профілю та «Розумного фону» в диспетчері завдань");
    let mut rows = vec![
        Row::Header(t!("Никогда не замедлять", "Never slow these apps", ar: "عدم إبطاء هذه التطبيقات أبدًا", ja: "速度を落とさないアプリ", pt: "Nunca desacelerar estes apps", zh: "从不降速的应用", cs: "Tyto aplikace nikdy nezpomalovat", es: "No ralentizar nunca estas aplicaciones", de: "Diese Apps nie verlangsamen", fr: "Ne jamais ralentir ces applications", tr: "Bu uygulamaları asla yavaşlatma", tw: "永不降速的應用程式", ko: "속도를 낮추지 않을 앱", uk: "Ніколи не сповільнювати").into()),
        Row::Hint(Box::new(add), hint.into()),
    ];
    rows.extend(list.iter().map(|n| Row::Item(n.clone(), t!("Удалить", "Remove", ar: "إزالة", ja: "削除", pt: "Remover", zh: "移除", cs: "Odebrat", es: "Quitar", de: "Entfernen", fr: "Supprimer", tr: "Kaldır", tw: "移除", ko: "제거", uk: "Видалити").into(), Cmd::RemoveNoSlow(n.clone()))));
    rows
}

/// Asks for a program and adds it. The text to show, None when cancelled.
pub(super) fn add(owner: HWND) -> Option<String> {
    let filter = format!("{}\0*.exe", t!("Программы", "Programs", ar: "البرامج", ja: "プログラム", pt: "Programas", zh: "程序", cs: "Programy", es: "Programas", de: "Programme", fr: "Programmes", tr: "Programlar", tw: "程式", ko: "프로그램", uk: "Програми"));
    let file = sys::pick_file(owner, &filter)?;
    let Some(name) = ns::exe_name(&file) else {
        return Some(t!("Выберите программу (.exe)", "Choose a program (.exe)", ar: "اختر برنامجًا (.exe)", ja: "プログラム (.exe) を選択してください", pt: "Escolha um programa (.exe)", zh: "请选择程序 (.exe)", cs: "Vyberte program (.exe)", es: "Elige un programa (.exe)", de: "Wählen Sie ein Programm (.exe)", fr: "Choisissez un programme (.exe)", tr: "Bir program seçin (.exe)", tw: "請選擇程式 (.exe)", ko: "프로그램(.exe)을 선택하세요", uk: "Виберіть програму (.exe)").into());
    };
    if ns::protected(&name) {
        return Some(tf!("{} и так не замедляется", "{} is never slowed already", ar: "{} لا يُبطَّأ بالفعل", ja: "{} はすでに対象外です", pt: "{} já nunca é desacelerado", zh: "{} 已不会被降速", cs: "{} se už nikdy nezpomaluje", es: "{} ya no se ralentiza nunca", de: "{} wird bereits nie verlangsamt", fr: "{} n’est déjà jamais ralenti", tr: "{} zaten hiç yavaşlatılmıyor", tw: "{} 已不會被降速", ko: "{}은(는) 이미 속도를 낮추지 않습니다", uk: "{} і так не сповільнюється", name));
    }
    Some(match ns::set(&name, true) {
        Ok(()) => tf!("Добавлено: {}", "Added: {}", ar: "تمت الإضافة: {}", ja: "追加しました: {}", pt: "Adicionado: {}", zh: "已添加：{}", cs: "Přidáno: {}", es: "Añadido: {}", de: "Hinzugefügt: {}", fr: "Ajouté : {}", tr: "Eklendi: {}", tw: "已新增：{}", ko: "추가됨: {}", uk: "Додано: {}", name),
        Err(e) => e.to_string(),
    })
}

/// Takes a program out of the list. The text to show.
pub(super) fn remove(name: &str) -> String {
    match ns::set(name, false) {
        Ok(()) => tf!("Удалено: {}", "Removed: {}", ar: "تمت الإزالة: {}", ja: "削除しました: {}", pt: "Removido: {}", zh: "已移除：{}", cs: "Odebráno: {}", es: "Quitado: {}", de: "Entfernt: {}", fr: "Supprimé : {}", tr: "Kaldırıldı: {}", tw: "已移除：{}", ko: "제거됨: {}", uk: "Видалено: {}", name),
        Err(e) => e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_app_has_a_row_that_removes_it() {
        let rows = rows_for(&["a.exe".to_string(), "b.exe".to_string()]);
        assert!(matches!(&rows[0], Row::Header(_)));
        assert!(matches!(&rows[1], Row::Hint(r, _) if matches!(r.as_ref(), Row::Item(_, _, Cmd::AddNoSlow))));
        let apps: Vec<(&str, &str)> = rows[2..].iter().filter_map(|r| if let Row::Item(l, _, Cmd::RemoveNoSlow(n)) = r { Some((l.as_str(), n.as_str())) } else { None }).collect();
        assert_eq!(apps, [("a.exe", "a.exe"), ("b.exe", "b.exe")]);
        assert_eq!(rows_for(&[]).len(), 2, "an empty list still offers to add one");
    }
}
