//! Labs › Classic indicator strings: the Labs card title and summary.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Classic indicator", ["Klasyczny wskaźnik", "经典指示器", "クラシックインジケータ", "Klassische Anzeige", "Indicador clásico", "Класичний індикатор"]),
    ("Show Voinc's classic slim red recording bar instead of the dot indicator", ["Pokazuj klasyczny wąski czerwony pasek nagrywania Voinc zamiast wskaźnika kropkowego", "显示 Voinc 经典的细长红色录音条，而不是点阵指示器", "ドットインジケータの代わりに Voinc のクラシックな細い赤い録音バーを表示します", "Zeige den klassischen schmalen roten Aufnahmebalken von Voinc statt der Punktanzeige", "Muestra la clásica barra roja delgada de grabación de Voinc en lugar del indicador de puntos", "Показувати класичну вузьку червону смужку запису Voinc замість точкового індикатора"]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Classic indicator", "Indicateur classique"),
    (
        "Show Voinc's classic slim red recording bar instead of the dot indicator",
        "Affichez la fine barre rouge d'enregistrement classique de Voinc au lieu de l'indicateur à points",
    ),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Classic indicator", "Indicador clássico"),
    (
        "Show Voinc's classic slim red recording bar instead of the dot indicator",
        "Mostre a clássica barra vermelha fina de gravação do Voinc em vez do indicador de pontos",
    ),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Classic indicator", "Классический индикатор"),
    (
        "Show Voinc's classic slim red recording bar instead of the dot indicator",
        "Показывать классическую узкую красную полоску записи Voinc вместо точечного индикатора",
    ),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Classic indicator", "Klasszikus jelző"),
    (
        "Show Voinc's classic slim red recording bar instead of the dot indicator",
        "A pontjelző helyett a Voinc klasszikus keskeny piros felvételi sávját jeleníti meg",
    ),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Classic indicator", "Klasik gösterge"),
    (
        "Show Voinc's classic slim red recording bar instead of the dot indicator",
        "Nokta göstergesi yerine Voinc'in klasik ince kırmızı kayıt çubuğunu gösterin",
    ),
];
