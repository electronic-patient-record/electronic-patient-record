//! The service's fixed sentences in the 52 locales of the clinician UI (WL-9, first slice).
//!
//! **Every table here is machine-written and has not been reviewed by a speaker.** Nothing in this
//! crate may call one reviewed; the review record is `governance/translation-review.md` at the
//! repository root. The codes beside a message (`error_codes`, `conflict_codes`, `code`) are
//! language-neutral and are never translated.
//!
//! The catalogue holds the sixteen sentences the service builds from fixed wording ([`ENGLISH`]). A
//! sentence that carries patient data or a database message is not in it and is never translated, so
//! the rule "fixed wording, never a database message or patient data" holds in every language.
//! [`translate_mw`] reads `Accept-Language` and, on an error answer that is exactly one of these
//! sentences, replaces it with the locale's words, keeps the English beside it (an `en` member of the
//! problem body) and sets `Content-Language`. Any other answer, and any locale not known, is left
//! as it was.
//!
//! A locale is `<language>-<region>`, lowercase (`pt-br`, `zh-tw`). A region reads its language's
//! table, except `zh-tw` (Traditional characters) and `pt-pt` (European Portuguese), which have their
//! own.

use axum::{
    body::{Body, to_bytes},
    extract::Request,
    http::{HeaderValue, header},
    middleware::Next,
    response::Response,
};
use serde_json::Value;

/// The 52 locales the repository supports, the same list as `LOCALES` in the clinician UI.
pub const LOCALES: [&str; 52] = [
    "ar-001", "ar-dz", "ar-eg", "bn-001", "bn-bd", "bn-in", "cy-001", "cy-ar", "cy-gb", "de-001",
    "de-at", "de-de", "en-001", "en-gb", "en-us", "es-001", "es-es", "es-mx", "fr-001", "fr-ca",
    "fr-fr", "hi-001", "hi-in", "hi-np", "id-001", "id-id", "id-my", "it-001", "it-it", "ja-001",
    "ja-jp", "ko-001", "ko-kr", "sw-001", "sw-tz", "sv-001", "sv-se", "nl-001", "nl-nl", "pt-001",
    "pt-br", "pt-pt", "ur-001", "da-001", "vi-001", "vi-vn", "ru-001", "ru-by", "ru-ru", "zh-001",
    "zh-cn", "zh-tw",
];

/// How many sentences the catalogue holds.
pub const COUNT: usize = 16;

/// One language's sentences, in the order of [`ENGLISH`].
pub(crate) type Table = [&'static str; COUNT];

/// The English sentences, as the service builds them. The other tables follow this order.
pub const ENGLISH: Table = [
    "forbidden",
    "not found",
    "internal error",
    "the record was refused",
    "version conflict",
    "the record cannot be reached just now; try again shortly",
    "possible duplicate",
    "this record was merged into another: change that one",
    "unknown X-Purpose-Of-Use",
    "unknown X-Permission-Basis",
    "time must be an RFC 3339 time with an offset or Z",
    "time is in the future",
    "the request contains a NUL byte",
    "the date cannot be read",
    "checkpoint_id must be a whole number",
    "this record is a temporary identity: giving a real identity needs a reason",
];

const ZH: Table = [
    "禁止访问",
    "未找到",
    "内部错误",
    "该记录被拒绝",
    "版本冲突",
    "暂时无法访问该记录；请稍后再试",
    "可能是重复记录",
    "该记录已合并到另一条记录：请修改那一条",
    "未知的 X-Purpose-Of-Use",
    "未知的 X-Permission-Basis",
    "时间必须是带偏移量或 Z 的 RFC 3339 时间",
    "时间在未来",
    "请求包含 NUL 字节",
    "无法读取该日期",
    "checkpoint_id 必须是整数",
    "此记录是临时身份：提供真实身份需要说明原因",
];

const ZH_TW: Table = [
    "禁止存取",
    "找不到",
    "內部錯誤",
    "該記錄被拒絕",
    "版本衝突",
    "暫時無法存取該記錄；請稍後再試",
    "可能是重複記錄",
    "該記錄已合併到另一筆記錄：請修改那一筆",
    "未知的 X-Purpose-Of-Use",
    "未知的 X-Permission-Basis",
    "時間必須是帶偏移量或 Z 的 RFC 3339 時間",
    "時間在未來",
    "請求包含 NUL 位元組",
    "無法讀取該日期",
    "checkpoint_id 必須是整數",
    "此記錄是臨時身分：提供真實身分需要說明原因",
];

const HI: Table = [
    "निषिद्ध",
    "नहीं मिला",
    "आंतरिक त्रुटि",
    "रिकॉर्ड अस्वीकार कर दिया गया",
    "संस्करण में टकराव",
    "रिकॉर्ड अभी उपलब्ध नहीं है; कृपया थोड़ी देर में पुनः प्रयास करें",
    "संभावित डुप्लिकेट",
    "यह रिकॉर्ड किसी अन्य में मिला दिया गया है: उसे बदलें",
    "अज्ञात X-Purpose-Of-Use",
    "अज्ञात X-Permission-Basis",
    "समय ऑफ़सेट या Z सहित RFC 3339 समय होना चाहिए",
    "समय भविष्य में है",
    "अनुरोध में NUL बाइट है",
    "तारीख़ पढ़ी नहीं जा सकती",
    "checkpoint_id एक पूर्ण संख्या होनी चाहिए",
    "यह रिकॉर्ड एक अस्थायी पहचान है: वास्तविक पहचान देने के लिए कारण चाहिए",
];

const CY: Table = [
    "gwaharddedig",
    "heb ei ganfod",
    "gwall mewnol",
    "gwrthodwyd y cofnod",
    "gwrthdaro fersiwn",
    "ni ellir cyrraedd y cofnod ar hyn o bryd; ceisiwch eto cyn bo hir",
    "dyblyg posibl",
    "cafodd y cofnod hwn ei uno i un arall: newidiwch y llall",
    "X-Purpose-Of-Use anhysbys",
    "X-Permission-Basis anhysbys",
    "rhaid i'r amser fod yn amser RFC 3339 gyda gwrthbwyso neu Z",
    "mae'r amser yn y dyfodol",
    "mae'r cais yn cynnwys beit NUL",
    "ni ellir darllen y dyddiad",
    "rhaid i checkpoint_id fod yn rhif cyfan",
    "hunaniaeth dros dro yw'r cofnod hwn: mae angen rheswm i roi hunaniaeth go iawn",
];

const AR: Table = [
    "ممنوع",
    "غير موجود",
    "خطأ داخلي",
    "تم رفض السجل",
    "تعارض في الإصدار",
    "لا يمكن الوصول إلى السجل الآن؛ حاول مرة أخرى بعد قليل",
    "تكرار محتمل",
    "تم دمج هذا السجل في سجل آخر: عدّل ذلك السجل",
    "قيمة X-Purpose-Of-Use غير معروفة",
    "قيمة X-Permission-Basis غير معروفة",
    "يجب أن يكون الوقت بصيغة RFC 3339 مع إزاحة أو Z",
    "الوقت في المستقبل",
    "يحتوي الطلب على بايت NUL",
    "تعذّرت قراءة التاريخ",
    "يجب أن يكون checkpoint_id عددًا صحيحًا",
    "هذا السجل هوية مؤقتة: إعطاء هوية حقيقية يتطلب سببًا",
];

const ES: Table = [
    "prohibido",
    "no encontrado",
    "error interno",
    "se rechazó el registro",
    "conflicto de versión",
    "no se puede acceder al registro en este momento; inténtelo de nuevo en breve",
    "posible duplicado",
    "este registro se fusionó con otro: modifique ese otro",
    "X-Purpose-Of-Use desconocido",
    "X-Permission-Basis desconocido",
    "la hora debe ser una hora RFC 3339 con desfase o Z",
    "la hora está en el futuro",
    "la solicitud contiene un byte NUL",
    "no se puede leer la fecha",
    "checkpoint_id debe ser un número entero",
    "este registro es una identidad temporal: dar una identidad real requiere un motivo",
];

const FR: Table = [
    "interdit",
    "introuvable",
    "erreur interne",
    "le dossier a été refusé",
    "conflit de version",
    "le dossier est inaccessible pour le moment ; réessayez dans un instant",
    "doublon possible",
    "ce dossier a été fusionné avec un autre : modifiez celui-là",
    "X-Purpose-Of-Use inconnu",
    "X-Permission-Basis inconnu",
    "l'heure doit être une heure RFC 3339 avec décalage ou Z",
    "l'heure est dans le futur",
    "la requête contient un octet NUL",
    "la date est illisible",
    "checkpoint_id doit être un nombre entier",
    "ce dossier est une identité temporaire : donner une identité réelle exige un motif",
];

const RU: Table = [
    "запрещено",
    "не найдено",
    "внутренняя ошибка",
    "запись отклонена",
    "конфликт версий",
    "запись сейчас недоступна; повторите попытку чуть позже",
    "возможный дубликат",
    "эта запись объединена с другой: измените ту",
    "неизвестное значение X-Purpose-Of-Use",
    "неизвестное значение X-Permission-Basis",
    "время должно быть временем RFC 3339 со смещением или Z",
    "время находится в будущем",
    "запрос содержит байт NUL",
    "не удаётся прочитать дату",
    "checkpoint_id должен быть целым числом",
    "эта запись — временная личность: для указания настоящей личности нужна причина",
];

const BN: Table = [
    "নিষিদ্ধ",
    "পাওয়া যায়নি",
    "অভ্যন্তরীণ ত্রুটি",
    "রেকর্ডটি প্রত্যাখ্যান করা হয়েছে",
    "সংস্করণের দ্বন্দ্ব",
    "এখন রেকর্ডটি পাওয়া যাচ্ছে না; একটু পরে আবার চেষ্টা করুন",
    "সম্ভাব্য প্রতিলিপি",
    "এই রেকর্ডটি অন্য একটিতে একীভূত হয়েছে: সেটি পরিবর্তন করুন",
    "অজানা X-Purpose-Of-Use",
    "অজানা X-Permission-Basis",
    "সময় অবশ্যই অফসেট বা Z সহ RFC 3339 সময় হতে হবে",
    "সময়টি ভবিষ্যতে",
    "অনুরোধে একটি NUL বাইট আছে",
    "তারিখটি পড়া যাচ্ছে না",
    "checkpoint_id অবশ্যই একটি পূর্ণসংখ্যা হতে হবে",
    "এই রেকর্ডটি একটি অস্থায়ী পরিচয়: প্রকৃত পরিচয় দিতে কারণ লাগবে",
];

const ID: Table = [
    "dilarang",
    "tidak ditemukan",
    "kesalahan internal",
    "rekam ditolak",
    "konflik versi",
    "rekam tidak dapat dijangkau saat ini; coba lagi sebentar lagi",
    "kemungkinan duplikat",
    "rekam ini telah digabungkan ke rekam lain: ubah rekam itu",
    "X-Purpose-Of-Use tidak dikenal",
    "X-Permission-Basis tidak dikenal",
    "waktu harus berupa waktu RFC 3339 dengan offset atau Z",
    "waktu berada di masa depan",
    "permintaan berisi byte NUL",
    "tanggal tidak dapat dibaca",
    "checkpoint_id harus berupa bilangan bulat",
    "rekam ini adalah identitas sementara: memberikan identitas asli memerlukan alasan",
];

const JA: Table = [
    "禁止されています",
    "見つかりません",
    "内部エラー",
    "記録は拒否されました",
    "バージョンの競合",
    "現在この記録に接続できません。しばらくしてからもう一度お試しください",
    "重複の可能性があります",
    "この記録は別の記録に統合されました。そちらを変更してください",
    "不明な X-Purpose-Of-Use",
    "不明な X-Permission-Basis",
    "時刻はオフセットまたは Z を含む RFC 3339 形式でなければなりません",
    "時刻が未来です",
    "リクエストに NUL バイトが含まれています",
    "日付を読み取れません",
    "checkpoint_id は整数でなければなりません",
    "この記録は仮の本人情報です。実際の本人情報を入力するには理由が必要です",
];

const KO: Table = [
    "금지됨",
    "찾을 수 없음",
    "내부 오류",
    "기록이 거부되었습니다",
    "버전 충돌",
    "지금은 기록에 접근할 수 없습니다. 잠시 후 다시 시도하십시오",
    "중복 가능성",
    "이 기록은 다른 기록에 병합되었습니다. 그 기록을 변경하십시오",
    "알 수 없는 X-Purpose-Of-Use",
    "알 수 없는 X-Permission-Basis",
    "시간은 오프셋 또는 Z가 있는 RFC 3339 시간이어야 합니다",
    "시간이 미래입니다",
    "요청에 NUL 바이트가 포함되어 있습니다",
    "날짜를 읽을 수 없습니다",
    "checkpoint_id는 정수여야 합니다",
    "이 기록은 임시 신원입니다. 실제 신원을 입력하려면 사유가 필요합니다",
];

const SW: Table = [
    "imekatazwa",
    "haikupatikana",
    "hitilafu ya ndani",
    "rekodi imekataliwa",
    "mgongano wa toleo",
    "rekodi haiwezi kufikiwa kwa sasa; jaribu tena baadaye kidogo",
    "huenda ni nakala rudufu",
    "rekodi hii imeunganishwa na nyingine: ibadilishe hiyo",
    "X-Purpose-Of-Use isiyojulikana",
    "X-Permission-Basis isiyojulikana",
    "wakati lazima uwe wakati wa RFC 3339 wenye kosa la saa au Z",
    "wakati uko siku zijazo",
    "ombi lina baiti ya NUL",
    "tarehe haiwezi kusomwa",
    "checkpoint_id lazima iwe nambari kamili",
    "rekodi hii ni utambulisho wa muda: kutoa utambulisho halisi kunahitaji sababu",
];

const SV: Table = [
    "förbjudet",
    "hittades inte",
    "internt fel",
    "journalen avvisades",
    "versionskonflikt",
    "journalen kan inte nås just nu; försök igen om en stund",
    "möjlig dubblett",
    "den här journalen har slagits ihop med en annan: ändra den",
    "okänd X-Purpose-Of-Use",
    "okänd X-Permission-Basis",
    "tiden måste vara en RFC 3339-tid med förskjutning eller Z",
    "tiden ligger i framtiden",
    "begäran innehåller en NUL-byte",
    "datumet går inte att läsa",
    "checkpoint_id måste vara ett heltal",
    "den här journalen har en tillfällig identitet: för att ange en riktig identitet krävs en orsak",
];

const NL: Table = [
    "verboden",
    "niet gevonden",
    "interne fout",
    "het dossier is geweigerd",
    "versieconflict",
    "het dossier is nu niet bereikbaar; probeer het zo opnieuw",
    "mogelijk dubbel",
    "dit dossier is samengevoegd met een ander: wijzig dat andere",
    "onbekende X-Purpose-Of-Use",
    "onbekende X-Permission-Basis",
    "de tijd moet een RFC 3339-tijd zijn met offset of Z",
    "de tijd ligt in de toekomst",
    "het verzoek bevat een NUL-byte",
    "de datum kan niet worden gelezen",
    "checkpoint_id moet een geheel getal zijn",
    "dit dossier is een tijdelijke identiteit: een echte identiteit geven vraagt een reden",
];

const VI: Table = [
    "bị cấm",
    "không tìm thấy",
    "lỗi nội bộ",
    "hồ sơ bị từ chối",
    "xung đột phiên bản",
    "hiện không thể truy cập hồ sơ; hãy thử lại sau ít phút",
    "có thể trùng lặp",
    "hồ sơ này đã được gộp vào hồ sơ khác: hãy sửa hồ sơ đó",
    "X-Purpose-Of-Use không xác định",
    "X-Permission-Basis không xác định",
    "thời gian phải là thời gian RFC 3339 có độ lệch hoặc Z",
    "thời gian nằm ở tương lai",
    "yêu cầu chứa byte NUL",
    "không đọc được ngày",
    "checkpoint_id phải là số nguyên",
    "hồ sơ này là danh tính tạm thời: cung cấp danh tính thật cần có lý do",
];

const DE: Table = [
    "verboten",
    "nicht gefunden",
    "interner Fehler",
    "die Akte wurde abgelehnt",
    "Versionskonflikt",
    "die Akte ist gerade nicht erreichbar; bitte in Kürze erneut versuchen",
    "mögliches Duplikat",
    "diese Akte wurde mit einer anderen zusammengeführt: ändern Sie jene",
    "unbekannter X-Purpose-Of-Use",
    "unbekannte X-Permission-Basis",
    "die Zeit muss eine RFC-3339-Zeit mit Offset oder Z sein",
    "die Zeit liegt in der Zukunft",
    "die Anfrage enthält ein NUL-Byte",
    "das Datum kann nicht gelesen werden",
    "checkpoint_id muss eine ganze Zahl sein",
    "diese Akte ist eine vorläufige Identität: für eine echte Identität ist ein Grund nötig",
];

const PT: Table = [
    "proibido",
    "não encontrado",
    "erro interno",
    "o registro foi recusado",
    "conflito de versão",
    "não é possível acessar o registro agora; tente novamente em instantes",
    "possível duplicata",
    "este registro foi mesclado a outro: altere o outro",
    "X-Purpose-Of-Use desconhecido",
    "X-Permission-Basis desconhecido",
    "o horário deve ser um horário RFC 3339 com deslocamento ou Z",
    "o horário está no futuro",
    "a requisição contém um byte NUL",
    "não é possível ler a data",
    "checkpoint_id deve ser um número inteiro",
    "este registro é uma identidade temporária: informar uma identidade real exige um motivo",
];

const PT_PT: Table = [
    "proibido",
    "não encontrado",
    "erro interno",
    "o registo foi recusado",
    "conflito de versão",
    "não é possível aceder ao registo neste momento; tente novamente dentro de instantes",
    "possível duplicado",
    "este registo foi fundido com outro: altere o outro",
    "X-Purpose-Of-Use desconhecido",
    "X-Permission-Basis desconhecido",
    "a hora deve ser uma hora RFC 3339 com desvio ou Z",
    "a hora está no futuro",
    "o pedido contém um byte NUL",
    "não é possível ler a data",
    "checkpoint_id deve ser um número inteiro",
    "este registo é uma identidade temporária: indicar uma identidade real exige um motivo",
];

const UR: Table = [
    "ممنوع",
    "نہیں ملا",
    "اندرونی خرابی",
    "ریکارڈ مسترد کر دیا گیا",
    "ورژن کا ٹکراؤ",
    "ریکارڈ ابھی دستیاب نہیں؛ تھوڑی دیر بعد دوبارہ کوشش کریں",
    "ممکنہ نقل",
    "یہ ریکارڈ کسی دوسرے میں ضم ہو چکا ہے: اسے تبدیل کریں",
    "نامعلوم X-Purpose-Of-Use",
    "نامعلوم X-Permission-Basis",
    "وقت آفسیٹ یا Z کے ساتھ RFC 3339 وقت ہونا چاہیے",
    "وقت مستقبل میں ہے",
    "درخواست میں NUL بائٹ ہے",
    "تاریخ پڑھی نہیں جا سکتی",
    "checkpoint_id ایک مکمل عدد ہونا چاہیے",
    "یہ ریکارڈ ایک عارضی شناخت ہے: اصل شناخت دینے کے لیے وجہ درکار ہے",
];

const DA: Table = [
    "forbudt",
    "ikke fundet",
    "intern fejl",
    "journalen blev afvist",
    "versionskonflikt",
    "journalen kan ikke nås lige nu; prøv igen om lidt",
    "mulig dublet",
    "denne journal er slået sammen med en anden: ret den i stedet",
    "ukendt X-Purpose-Of-Use",
    "ukendt X-Permission-Basis",
    "tidspunktet skal være et RFC 3339-tidspunkt med forskydning eller Z",
    "tidspunktet ligger i fremtiden",
    "anmodningen indeholder en NUL-byte",
    "datoen kan ikke læses",
    "checkpoint_id skal være et heltal",
    "denne journal er en midlertidig identitet: at angive en rigtig identitet kræver en begrundelse",
];

const IT: Table = [
    "vietato",
    "non trovato",
    "errore interno",
    "la cartella è stata rifiutata",
    "conflitto di versione",
    "la cartella non è raggiungibile al momento; riprova tra poco",
    "possibile duplicato",
    "questa cartella è stata unita a un'altra: modifica quella",
    "X-Purpose-Of-Use sconosciuto",
    "X-Permission-Basis sconosciuto",
    "l'ora deve essere un'ora RFC 3339 con scostamento o Z",
    "l'ora è nel futuro",
    "la richiesta contiene un byte NUL",
    "la data non può essere letta",
    "checkpoint_id deve essere un numero intero",
    "questa cartella è un'identità temporanea: indicare un'identità reale richiede un motivo",
];

/// The table for `locale`: its own if it has one, else its language's. `None` for English and for a
/// locale of no known language.
pub(crate) fn table(locale: &str) -> Option<&'static Table> {
    let l = locale.trim().to_ascii_lowercase().replace('_', "-");
    match l.as_str() {
        "zh-tw" => return Some(&ZH_TW),
        "pt-pt" => return Some(&PT_PT),
        _ => {}
    }
    Some(match l.split('-').next().unwrap_or("") {
        "zh" => &ZH,
        "hi" => &HI,
        "cy" => &CY,
        "ar" => &AR,
        "es" => &ES,
        "fr" => &FR,
        "ru" => &RU,
        "bn" => &BN,
        "id" => &ID,
        "ja" => &JA,
        "ko" => &KO,
        "sw" => &SW,
        "sv" => &SV,
        "nl" => &NL,
        "vi" => &VI,
        "de" => &DE,
        "pt" => &PT,
        "ur" => &UR,
        "da" => &DA,
        "it" => &IT,
        _ => return None,
    })
}

/// The words for the English sentence `english` in `locale`: `None` when the sentence is not in the
/// catalogue or the locale reads English.
#[must_use]
pub fn translate(english: &str, locale: &str) -> Option<&'static str> {
    let at = ENGLISH.iter().position(|e| *e == english)?;
    table(locale).and_then(|t| t.get(at).copied())
}

/// The first locale in an `Accept-Language` value that this catalogue serves, by quality then order.
/// `fr-CA` is `fr-ca`; `fr` and an unlisted region of a known language (`fr-BE`) read `fr-001`.
/// English, a language with no table and a bad value give `None`.
#[must_use]
pub fn negotiate(accept_language: &str) -> Option<&'static str> {
    let mut wanted: Vec<(f32, usize, &str)> = accept_language
        .split(',')
        .enumerate()
        .filter_map(|(i, part)| {
            let mut bits = part.split(';');
            let tag = bits.next()?.trim();
            let q = bits
                .find_map(|b| b.trim().strip_prefix("q=").map(str::trim))
                .map_or(Some(1.0), |q| q.parse::<f32>().ok())?;
            (q > 0.0 && !tag.is_empty() && tag != "*").then_some((q, i, tag))
        })
        .collect();
    wanted.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, _, tag) in wanted {
        let l = tag.to_ascii_lowercase().replace('_', "-");
        let language = l.split('-').next().unwrap_or("");
        if language == "en" {
            return None;
        }
        if let Some(exact) = LOCALES.iter().find(|x| **x == l) {
            return Some(exact);
        }
        if let Some(base) = LOCALES
            .iter()
            .find(|x| **x == format!("{language}-001").as_str())
        {
            return Some(base);
        }
    }
    None
}

/// The `Content-Language` tag for a locale of [`LOCALES`]: `fr-001` is `fr`, `fr-ca` is `fr-CA`.
#[must_use]
pub fn content_language(locale: &str) -> String {
    match locale.split_once('-') {
        Some((language, region)) if region != "001" => {
            format!("{language}-{}", region.to_ascii_uppercase())
        }
        Some((language, _)) => language.to_string(),
        None => locale.to_string(),
    }
}

/// Swap each catalogue sentence in `body` for `locale`'s words; whether any changed. A problem body
/// holds one in `detail` and in each line of `errors`; an `OperationOutcome` holds it in each issue's
/// `diagnostics`. The English of a changed `detail` goes to `en`.
fn translate_body(body: &mut Value, locale: &str) -> bool {
    let mut changed = false;
    let swap = |v: &mut Value| {
        if let Some(words) = v.as_str().and_then(|s| translate(s, locale)) {
            *v = Value::String(words.to_string());
            true
        } else {
            false
        }
    };
    if let Some(detail) = body.get_mut("detail") {
        let english = detail.clone();
        if swap(detail) {
            changed = true;
            body["en"] = english;
        }
    }
    if let Some(lines) = body.get_mut("errors").and_then(Value::as_array_mut) {
        for line in lines {
            changed |= swap(line);
        }
    }
    if let Some(issues) = body.get_mut("issue").and_then(Value::as_array_mut) {
        for issue in issues {
            if let Some(d) = issue.get_mut("diagnostics") {
                changed |= swap(d);
            }
        }
    }
    changed
}

/// The most an error body may be for this to read it. A larger one is passed on untouched.
const MAX_BODY: usize = 1 << 20;

/// Answer an error in the language `Accept-Language` asks for, when the catalogue has its words.
/// Only a 4xx or 5xx `application/problem+json` or `application/fhir+json` body is read; its status,
/// codes and every other member stay as they were.
pub async fn translate_mw(req: Request, next: Next) -> Response {
    let locale = req
        .headers()
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok())
        .and_then(negotiate);
    let response = next.run(req).await;
    let Some(locale) = locale else {
        return response;
    };
    let is_error_json = (response.status().is_client_error()
        || response.status().is_server_error())
        && response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|t| {
                t.starts_with("application/problem+json") || t.starts_with("application/fhir+json")
            });
    if !is_error_json {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_BODY).await else {
        // Too large or unreadable: the original body is gone, so say a plain failure.
        parts.headers.remove(header::CONTENT_LENGTH);
        return Response::from_parts(parts, Body::empty());
    };
    let Ok(mut json) = serde_json::from_slice::<Value>(&bytes) else {
        return Response::from_parts(parts, Body::from(bytes));
    };
    if !translate_body(&mut json, locale) {
        return Response::from_parts(parts, Body::from(bytes));
    }
    let out = json.to_string();
    parts.headers.remove(header::CONTENT_LENGTH);
    if let Ok(v) = HeaderValue::from_str(&content_language(locale)) {
        parts.headers.insert(header::CONTENT_LANGUAGE, v);
    }
    parts
        .headers
        .append(header::VARY, HeaderValue::from_static("Accept-Language"));
    Response::from_parts(parts, Body::from(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api_error::ApiError;
    use axum::{Router, http::StatusCode, routing::get};
    use tower::ServiceExt;

    /// Sentences that read the same in a language as in English (a name or a header).
    const SAME: &[(&str, usize)] = &[];

    fn all_tables() -> Vec<(&'static str, &'static Table)> {
        LOCALES
            .iter()
            .filter(|l| !l.starts_with("en-"))
            .map(|l| (*l, table(l).expect("a table")))
            .collect()
    }

    #[test]
    fn the_list_has_52_distinct_locales_and_every_non_english_one_a_table() {
        let mut v = LOCALES.to_vec();
        v.sort_unstable();
        v.dedup();
        assert_eq!(v.len(), 52);
        assert_eq!(all_tables().len(), 49);
        assert!(table("en-gb").is_none() && table("xx-yy").is_none());
    }

    #[test]
    fn every_table_has_every_sentence_filled_and_not_in_english() {
        for (locale, t) in all_tables() {
            for (i, words) in t.iter().enumerate() {
                assert!(!words.trim().is_empty(), "{locale} #{i} is empty");
                assert!(
                    *words != ENGLISH[i] || SAME.contains(&(locale, i)),
                    "{locale} #{i} is English"
                );
                assert!(!words.contains('{'), "{locale} #{i} has a slot");
            }
        }
    }

    #[test]
    fn a_header_name_or_code_in_a_sentence_survives_in_every_language() {
        for (locale, t) in all_tables() {
            for (i, english) in ENGLISH.iter().enumerate() {
                for literal in [
                    "X-Purpose-Of-Use",
                    "X-Permission-Basis",
                    "checkpoint_id",
                    "RFC 3339",
                    "NUL",
                ] {
                    if english.contains(literal) {
                        assert!(
                            t[i].replace("RFC-3339", "RFC 3339").contains(literal),
                            "{locale} #{i} lost {literal}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_region_reads_its_language_and_two_have_their_own() {
        assert_eq!(
            translate("not found", "fr-ca"),
            translate("not found", "fr-001")
        );
        assert_eq!(translate("not found", "FR_FR"), Some("introuvable"));
        assert_ne!(
            translate("the record was refused", "pt-pt"),
            translate("the record was refused", "pt-br")
        );
        assert_ne!(
            translate("not found", "zh-tw"),
            translate("not found", "zh-cn")
        );
        assert_eq!(translate("not found", "en-us"), None);
        assert_eq!(translate("a patient's own words", "fr"), None);
    }

    #[test]
    fn every_english_sentence_is_one_the_source_builds() {
        let mut source = String::new();
        let mut dirs = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(d).expect("src") {
                let p = e.expect("entry").path();
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("messages.rs") {
                    source.push_str(&std::fs::read_to_string(&p).expect("read"));
                }
            }
        }
        for english in ENGLISH {
            assert!(
                source.contains(&format!("\"{english}\"")),
                "no source builds {english:?}: the catalogue has drifted from the code"
            );
        }
    }

    #[test]
    fn accept_language_picks_by_quality_then_order() {
        assert_eq!(negotiate("fr-CA,fr;q=0.8,en;q=0.5"), Some("fr-ca"));
        assert_eq!(negotiate("fr-BE"), Some("fr-001"));
        assert_eq!(negotiate("de;q=0.4, es;q=0.9"), Some("es-001"));
        assert_eq!(negotiate("en-GB,fr;q=0.5"), None);
        assert_eq!(negotiate("xx, *;q=0.1"), None);
        assert_eq!(negotiate("fr;q=0"), None);
        assert_eq!(negotiate("zh-TW"), Some("zh-tw"));
        assert_eq!(negotiate("pt_PT"), Some("pt-pt"));
        assert_eq!(negotiate(""), None);
        assert_eq!(content_language("fr-ca"), "fr-CA");
        assert_eq!(content_language("ar-001"), "ar");
    }

    fn app() -> Router {
        Router::new()
            .route("/api/a", get(|| async { ApiError::forbidden() }))
            .route(
                "/api/b",
                get(|| async { ApiError::bad_request("a patient called Rivers") }),
            )
            .route(
                "/api/c",
                get(|| async {
                    ApiError::invalid(vec![
                        "the date cannot be read".into(),
                        "Rivers is not a number".into(),
                    ])
                }),
            )
            .route(
                "/fhir/R4/x",
                get(|| async { ApiError::not_found().into_fhir_response() }),
            )
            .route("/api/ok", get(|| async { "fine" }))
            .layer(axum::middleware::from_fn(translate_mw))
    }

    async fn get_json(
        path: &str,
        lang: Option<&str>,
    ) -> (StatusCode, axum::http::HeaderMap, Value) {
        let mut req = axum::http::Request::builder().uri(path);
        if let Some(l) = lang {
            req = req.header(header::ACCEPT_LANGUAGE, l);
        }
        let r = app()
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let (parts, body) = r.into_parts();
        let bytes = to_bytes(body, 1 << 16).await.unwrap();
        let v = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (parts.status, parts.headers, v)
    }

    #[tokio::test]
    async fn a_fixed_sentence_is_answered_in_the_language_asked_for_with_the_english_beside_it() {
        let (status, headers, v) = get_json("/api/a", Some("fr-CA, en;q=0.5")).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(v["detail"], "interdit");
        assert_eq!(v["en"], "forbidden");
        assert_eq!(v["status"], 403);
        assert_eq!(headers[header::CONTENT_LANGUAGE], "fr-CA");
        assert!(
            headers[header::CONTENT_TYPE]
                .to_str()
                .unwrap()
                .starts_with("application/problem+json")
        );
    }

    #[tokio::test]
    async fn english_no_header_and_an_unknown_language_leave_the_answer_alone() {
        for lang in [None, Some("en-GB"), Some("xx")] {
            let (_, headers, v) = get_json("/api/a", lang).await;
            assert_eq!(v["detail"], "forbidden", "{lang:?}");
            assert!(v.get("en").is_none());
            assert!(headers.get(header::CONTENT_LANGUAGE).is_none());
        }
    }

    #[tokio::test]
    async fn a_sentence_with_patient_words_is_never_translated_but_a_fixed_line_beside_it_is() {
        let (_, headers, v) = get_json("/api/b", Some("de")).await;
        assert_eq!(v["detail"], "a patient called Rivers");
        assert!(v.get("en").is_none() && headers.get(header::CONTENT_LANGUAGE).is_none());
        let (status, _, v) = get_json("/api/c", Some("de")).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(v["detail"], "die Akte wurde abgelehnt");
        assert_eq!(v["errors"][0], "das Datum kann nicht gelesen werden");
        assert_eq!(v["errors"][1], "Rivers is not a number");
    }

    #[tokio::test]
    async fn an_operation_outcome_and_a_success_follow_the_same_rule() {
        let (status, headers, v) = get_json("/fhir/R4/x", Some("ja")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(v["issue"][0]["diagnostics"], "見つかりません");
        assert_eq!(v["issue"][0]["code"], "not-found");
        assert_eq!(headers[header::CONTENT_LANGUAGE], "ja");
        let r = app()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/ok")
                    .header(header::ACCEPT_LANGUAGE, "ja")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(to_bytes(r.into_body(), 100).await.unwrap(), "fine");
    }
}
