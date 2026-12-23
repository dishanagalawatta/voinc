//! Labs › Sign in to proxies with Windows: its Labs card.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Sign in to proxies with Windows", ["Logowanie do serwerów proxy przez Windows", "使用 Windows 登录代理", "Windows でプロキシにサインイン", "Bei Proxys mit Windows anmelden", "Iniciar sesión en proxies con Windows", "Вхід до проксі через Windows"]),
    ("When your network's proxy asks for a sign-in, Voinc signs in with your Windows account so model downloads get through.", ["Gdy serwer proxy twojej sieci prosi o zalogowanie, Voinc loguje się twoim kontem Windows, aby pobieranie modeli działało.", "当你所在网络的代理要求登录时，Voinc 会使用你的 Windows 帐户登录，让模型下载顺利完成。", "ネットワークのプロキシがサインインを求めると、Voinc があなたの Windows アカウントでサインインし、モデルをダウンロードできるようにします。", "Wenn der Proxy deines Netzwerks eine Anmeldung verlangt, meldet sich Voinc mit deinem Windows-Konto an, damit Modell-Downloads durchkommen.", "Cuando el proxy de tu red pide iniciar sesión, Voinc inicia sesión con tu cuenta de Windows para que las descargas de modelos funcionen.", "Коли проксі вашої мережі просить увійти, Voinc входить із вашим обліковим записом Windows, щоб моделі завантажувалися."]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    (
        "Sign in to proxies with Windows",
        "Se connecter aux proxys avec Windows",
    ),
    (
        "When your network's proxy asks for a sign-in, Voinc signs in with your Windows account so model downloads get through.",
        "Quand le proxy de votre réseau demande une connexion, Voinc se connecte avec votre compte Windows pour que les téléchargements de modèles passent.",
    ),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    (
        "Sign in to proxies with Windows",
        "Entrar em proxies com o Windows",
    ),
    (
        "When your network's proxy asks for a sign-in, Voinc signs in with your Windows account so model downloads get through.",
        "Quando o proxy da sua rede pede login, o Voinc entra com sua conta do Windows para que os downloads de modelos funcionem.",
    ),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    (
        "Sign in to proxies with Windows",
        "Вход на прокси через Windows",
    ),
    (
        "When your network's proxy asks for a sign-in, Voinc signs in with your Windows account so model downloads get through.",
        "Когда прокси вашей сети просит войти, Voinc входит с вашей учётной записью Windows, чтобы модели скачивались.",
    ),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    (
        "Sign in to proxies with Windows",
        "Bejelentkezés proxykba a Windows-fiókkal",
    ),
    (
        "When your network's proxy asks for a sign-in, Voinc signs in with your Windows account so model downloads get through.",
        "Ha a hálózatod proxyja bejelentkezést kér, a Voinc a Windows-fiókoddal jelentkezik be, így a modellek letöltése sikerül.",
    ),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    (
        "Sign in to proxies with Windows",
        "Proxy'lerde Windows ile oturum aç",
    ),
    (
        "When your network's proxy asks for a sign-in, Voinc signs in with your Windows account so model downloads get through.",
        "Ağınızın proxy'si oturum açmanızı istediğinde Voinc, model indirmeleri geçebilsin diye Windows hesabınızla oturum açar.",
    ),
];
