//! The words of a [`ConflictCode`] in the 52 locales of the clinician UI (WL-9).
//!
//! **Every table here is machine-written and has not been reviewed by a speaker.** Nothing in this
//! crate may call one reviewed; the review record is `governance/translation-review.md` at the
//! repository root. A client should still prefer to translate the stable code itself; this is for a
//! caller that has only the matcher's text to show.
//!
//! A locale is `<language>-<region>`, lowercase and hyphenated (`pt-br`, `zh-tw`). A region reads its
//! language's table, except `zh-tw` (Traditional characters) and `pt-pt` (European Portuguese), which
//! have their own. A locale this crate does not know reads English, never an empty word. Numbers
//! keep Western digits and a point for the decimal, as `message()` does.

use crate::engine::{ConflictCode, GuardField};

/// The 52 locales the repository supports, the same list as `LOCALES` in the clinician UI.
pub const LOCALES: [&str; 52] = [
    "ar-001", "ar-dz", "ar-eg", "bn-001", "bn-bd", "bn-in", "cy-001", "cy-ar", "cy-gb", "de-001",
    "de-at", "de-de", "en-001", "en-gb", "en-us", "es-001", "es-es", "es-mx", "fr-001", "fr-ca",
    "fr-fr", "hi-001", "hi-in", "hi-np", "id-001", "id-id", "id-my", "it-001", "it-it", "ja-001",
    "ja-jp", "ko-001", "ko-kr", "sw-001", "sw-tz", "sv-001", "sv-se", "nl-001", "nl-nl", "pt-001",
    "pt-br", "pt-pt", "ur-001", "da-001", "vi-001", "vi-vn", "ru-001", "ru-by", "ru-ru", "zh-001",
    "zh-cn", "zh-tw",
];

/// One language's words: the three field names, then the fourteen sentences in the order of
/// [`ConflictCode`]'s variants. `{field}`, `{similarity}`, `{minimum}` and `{percent}` are slots.
pub(crate) struct Words {
    /// Given name, family name, birth date.
    fields: [&'static str; 3],
    /// One sentence per variant.
    texts: [&'static str; 14],
}

const EN: Words = Words {
    fields: ["given name", "family name", "birth date"],
    texts: [
        "different verified national health numbers",
        "same national health number but different birth dates",
        "same national health number but different names",
        "different verified IHIs",
        "same IHI but different birth dates",
        "same IHI but different names",
        "names sound alike but are spelled differently",
        "given and family names appear swapped",
        "one record has a given name the other lacks",
        "{field} not available to confirm the link",
        "{field} similarity {similarity} below {minimum}",
        "a temporary identity's names and birth date are not evidence",
        "no verified identifier is shared, so a person must decide",
        "only {percent}% of the evidence is present",
    ],
};

const ZH: Words = Words {
    fields: ["名", "姓", "出生日期"],
    texts: [
        "已核实的国民健康号码不同",
        "国民健康号码相同，但出生日期不同",
        "国民健康号码相同，但姓名不同",
        "已核实的 IHI 不同",
        "IHI 相同，但出生日期不同",
        "IHI 相同，但姓名不同",
        "姓名读音相近，但拼写不同",
        "名和姓似乎互换了",
        "一条记录有另一条记录没有的名",
        "{field}不可用，无法确认关联",
        "{field}相似度 {similarity}，低于 {minimum}",
        "临时身份的姓名和出生日期不能作为证据",
        "没有共同的已核实标识符，因此必须由人来决定",
        "只有 {percent}% 的证据存在",
    ],
};

const ZH_TW: Words = Words {
    fields: ["名", "姓", "出生日期"],
    texts: [
        "已核實的國民健康號碼不同",
        "國民健康號碼相同，但出生日期不同",
        "國民健康號碼相同，但姓名不同",
        "已核實的 IHI 不同",
        "IHI 相同，但出生日期不同",
        "IHI 相同，但姓名不同",
        "姓名讀音相近，但拼寫不同",
        "名和姓似乎互換了",
        "一筆記錄有另一筆記錄沒有的名",
        "{field}無法取得，無法確認關聯",
        "{field}相似度 {similarity}，低於 {minimum}",
        "臨時身分的姓名和出生日期不能作為證據",
        "沒有共同的已核實識別碼，因此必須由人來決定",
        "只有 {percent}% 的證據存在",
    ],
};

const HI: Words = Words {
    fields: ["पहला नाम", "उपनाम", "जन्म तिथि"],
    texts: [
        "सत्यापित राष्ट्रीय स्वास्थ्य संख्याएँ अलग-अलग हैं",
        "राष्ट्रीय स्वास्थ्य संख्या एक ही है, लेकिन जन्म तिथियाँ अलग हैं",
        "राष्ट्रीय स्वास्थ्य संख्या एक ही है, लेकिन नाम अलग हैं",
        "सत्यापित IHI अलग-अलग हैं",
        "IHI एक ही है, लेकिन जन्म तिथियाँ अलग हैं",
        "IHI एक ही है, लेकिन नाम अलग हैं",
        "नाम सुनने में एक जैसे हैं, लेकिन उनकी वर्तनी अलग है",
        "पहला नाम और उपनाम आपस में बदले हुए लगते हैं",
        "एक रिकॉर्ड में ऐसा पहला नाम है जो दूसरे में नहीं है",
        "लिंक की पुष्टि के लिए {field} उपलब्ध नहीं है",
        "{field} की समानता {similarity} है, जो {minimum} से कम है",
        "अस्थायी पहचान के नाम और जन्म तिथि प्रमाण नहीं हैं",
        "कोई सत्यापित पहचानकर्ता साझा नहीं है, इसलिए किसी व्यक्ति को निर्णय लेना होगा",
        "केवल {percent}% प्रमाण मौजूद हैं",
    ],
};

const CY: Words = Words {
    fields: ["enw cyntaf", "cyfenw", "dyddiad geni"],
    texts: [
        "rhifau iechyd cenedlaethol gwahanol sydd wedi'u gwirio",
        "yr un rhif iechyd cenedlaethol ond dyddiadau geni gwahanol",
        "yr un rhif iechyd cenedlaethol ond enwau gwahanol",
        "IHIau gwahanol sydd wedi'u gwirio",
        "yr un IHI ond dyddiadau geni gwahanol",
        "yr un IHI ond enwau gwahanol",
        "mae'r enwau'n swnio'n debyg ond maen nhw wedi'u sillafu'n wahanol",
        "mae'n ymddangos bod yr enw cyntaf a'r cyfenw wedi'u cyfnewid",
        "mae gan un cofnod enw cyntaf nad yw yn y llall",
        "nid yw {field} ar gael i gadarnhau'r cyswllt",
        "mae tebygrwydd {field} yn {similarity}, o dan {minimum}",
        "nid yw enwau a dyddiad geni hunaniaeth dros dro yn dystiolaeth",
        "nid oes dynodwr wedi'i wirio ar y cyd, felly rhaid i berson benderfynu",
        "dim ond {percent}% o'r dystiolaeth sy'n bresennol",
    ],
};

const AR: Words = Words {
    fields: ["الاسم الأول", "اسم العائلة", "تاريخ الميلاد"],
    texts: [
        "أرقام صحية وطنية موثّقة مختلفة",
        "الرقم الصحي الوطني نفسه لكن تواريخ الميلاد مختلفة",
        "الرقم الصحي الوطني نفسه لكن الأسماء مختلفة",
        "أرقام IHI موثّقة مختلفة",
        "رقم IHI نفسه لكن تواريخ الميلاد مختلفة",
        "رقم IHI نفسه لكن الأسماء مختلفة",
        "الاسمان متشابهان في النطق لكنهما مختلفان في الكتابة",
        "يبدو أن الاسم الأول واسم العائلة مقلوبان بين السجلين",
        "في أحد السجلين اسم أول ليس في الآخر",
        "{field} غير متوفر لتأكيد الربط",
        "تشابه {field} هو {similarity} وهو أقل من {minimum}",
        "أسماء الهوية المؤقتة وتاريخ ميلادها ليست دليلاً",
        "لا يوجد معرّف موثّق مشترك، لذلك يجب أن يقرر شخص",
        "نسبة الأدلة الموجودة {percent}% فقط",
    ],
};

const ES: Words = Words {
    fields: ["nombre", "apellido", "fecha de nacimiento"],
    texts: [
        "números nacionales de salud verificados distintos",
        "mismo número nacional de salud pero distintas fechas de nacimiento",
        "mismo número nacional de salud pero distintos nombres",
        "IHI verificados distintos",
        "mismo IHI pero distintas fechas de nacimiento",
        "mismo IHI pero distintos nombres",
        "los nombres suenan parecido pero se escriben distinto",
        "el nombre y el apellido parecen estar intercambiados",
        "un registro tiene un nombre que el otro no tiene",
        "{field}: no disponible para confirmar el vínculo",
        "similitud de {field}: {similarity}, por debajo de {minimum}",
        "los nombres y la fecha de nacimiento de una identidad temporal no son prueba",
        "no se comparte ningún identificador verificado, así que debe decidir una persona",
        "solo el {percent}% de las pruebas está presente",
    ],
};

const FR: Words = Words {
    fields: ["prénom", "nom de famille", "date de naissance"],
    texts: [
        "numéros nationaux de santé vérifiés différents",
        "même numéro national de santé mais dates de naissance différentes",
        "même numéro national de santé mais noms différents",
        "IHI vérifiés différents",
        "même IHI mais dates de naissance différentes",
        "même IHI mais noms différents",
        "les noms se prononcent de la même façon mais s'écrivent différemment",
        "le prénom et le nom de famille semblent inversés",
        "un dossier a un prénom que l'autre n'a pas",
        "{field} : non disponible pour confirmer le lien",
        "similarité de {field} : {similarity}, inférieure à {minimum}",
        "les noms et la date de naissance d'une identité temporaire ne sont pas une preuve",
        "aucun identifiant vérifié n'est partagé ; une personne doit donc décider",
        "seulement {percent} % des éléments de preuve sont présents",
    ],
};

const RU: Words = Words {
    fields: ["имя", "фамилия", "дата рождения"],
    texts: [
        "разные проверенные национальные номера здравоохранения",
        "один и тот же национальный номер здравоохранения, но разные даты рождения",
        "один и тот же национальный номер здравоохранения, но разные имена",
        "разные проверенные IHI",
        "один и тот же IHI, но разные даты рождения",
        "один и тот же IHI, но разные имена",
        "имена звучат похоже, но пишутся по-разному",
        "имя и фамилия, похоже, поменяны местами",
        "в одной записи есть имя, которого нет в другой",
        "{field}: недоступно для подтверждения связи",
        "сходство ({field}): {similarity}, ниже {minimum}",
        "имена и дата рождения временной личности не являются доказательством",
        "нет общего проверенного идентификатора, поэтому решать должен человек",
        "присутствует только {percent}% доказательств",
    ],
};

const BN: Words = Words {
    fields: ["প্রথম নাম", "পদবি", "জন্মতারিখ"],
    texts: [
        "যাচাই করা জাতীয় স্বাস্থ্য নম্বর আলাদা",
        "জাতীয় স্বাস্থ্য নম্বর একই, কিন্তু জন্মতারিখ আলাদা",
        "জাতীয় স্বাস্থ্য নম্বর একই, কিন্তু নাম আলাদা",
        "যাচাই করা IHI আলাদা",
        "IHI একই, কিন্তু জন্মতারিখ আলাদা",
        "IHI একই, কিন্তু নাম আলাদা",
        "নামগুলোর উচ্চারণ একই রকম, কিন্তু বানান আলাদা",
        "প্রথম নাম ও পদবি অদলবদল হয়ে গেছে বলে মনে হচ্ছে",
        "একটি রেকর্ডে এমন একটি প্রথম নাম আছে যা অন্যটিতে নেই",
        "সংযোগ নিশ্চিত করতে {field} পাওয়া যাচ্ছে না",
        "{field}-এর সাদৃশ্য {similarity}, যা {minimum}-এর নিচে",
        "অস্থায়ী পরিচয়ের নাম ও জন্মতারিখ প্রমাণ নয়",
        "কোনো যাচাই করা শনাক্তকারী একই নয়, তাই একজন ব্যক্তিকে সিদ্ধান্ত নিতে হবে",
        "প্রমাণের মাত্র {percent}% উপস্থিত আছে",
    ],
};

const ID: Words = Words {
    fields: ["nama depan", "nama belakang", "tanggal lahir"],
    texts: [
        "nomor kesehatan nasional terverifikasi yang berbeda",
        "nomor kesehatan nasional sama tetapi tanggal lahir berbeda",
        "nomor kesehatan nasional sama tetapi nama berbeda",
        "IHI terverifikasi yang berbeda",
        "IHI sama tetapi tanggal lahir berbeda",
        "IHI sama tetapi nama berbeda",
        "nama terdengar mirip tetapi ejaannya berbeda",
        "nama depan dan nama belakang tampak tertukar",
        "satu catatan memiliki nama depan yang tidak ada di catatan lainnya",
        "{field} tidak tersedia untuk mengonfirmasi tautan",
        "kemiripan {field} {similarity}, di bawah {minimum}",
        "nama dan tanggal lahir identitas sementara bukan bukti",
        "tidak ada pengenal terverifikasi yang sama, jadi seseorang harus memutuskan",
        "hanya {percent}% bukti yang ada",
    ],
};

const JA: Words = Words {
    fields: ["名", "姓", "生年月日"],
    texts: [
        "確認済みの国民健康番号が異なります",
        "国民健康番号は同じですが、生年月日が異なります",
        "国民健康番号は同じですが、氏名が異なります",
        "確認済みの IHI が異なります",
        "IHI は同じですが、生年月日が異なります",
        "IHI は同じですが、氏名が異なります",
        "名前の発音は似ていますが、綴りが異なります",
        "名と姓が入れ替わっているようです",
        "一方の記録にだけ、もう一方にない名があります",
        "リンクを確認するための{field}がありません",
        "{field}の類似度 {similarity} が {minimum} を下回っています",
        "一時的な本人情報の氏名と生年月日は証拠になりません",
        "確認済みの共通の識別子がないため、人が判断する必要があります",
        "証拠のうち存在するのは {percent}% だけです",
    ],
};

const KO: Words = Words {
    fields: ["이름", "성", "생년월일"],
    texts: [
        "확인된 국민 건강 번호가 서로 다릅니다",
        "국민 건강 번호는 같지만 생년월일이 다릅니다",
        "국민 건강 번호는 같지만 이름이 다릅니다",
        "확인된 IHI가 서로 다릅니다",
        "IHI는 같지만 생년월일이 다릅니다",
        "IHI는 같지만 이름이 다릅니다",
        "이름의 발음은 비슷하지만 철자가 다릅니다",
        "이름과 성이 서로 바뀐 것으로 보입니다",
        "한쪽 기록에만 다른 쪽에 없는 이름이 있습니다",
        "연결을 확인할 {field}을(를) 사용할 수 없습니다",
        "{field} 유사도 {similarity}이(가) {minimum}보다 낮습니다",
        "임시 신원의 이름과 생년월일은 증거가 아닙니다",
        "공통으로 확인된 식별자가 없으므로 사람이 결정해야 합니다",
        "증거의 {percent}%만 있습니다",
    ],
};

const SW: Words = Words {
    fields: ["jina la kwanza", "jina la ukoo", "tarehe ya kuzaliwa"],
    texts: [
        "nambari za kitaifa za afya zilizothibitishwa ni tofauti",
        "nambari ya kitaifa ya afya ni ile ile lakini tarehe za kuzaliwa ni tofauti",
        "nambari ya kitaifa ya afya ni ile ile lakini majina ni tofauti",
        "IHI zilizothibitishwa ni tofauti",
        "IHI ni ile ile lakini tarehe za kuzaliwa ni tofauti",
        "IHI ni ile ile lakini majina ni tofauti",
        "majina yanasikika kufanana lakini yameandikwa tofauti",
        "jina la kwanza na jina la ukoo yanaonekana kubadilishana",
        "rekodi moja ina jina la kwanza ambalo nyingine haina",
        "{field} — taarifa hii haipatikani ili kuthibitisha kiungo",
        "mfanano wa {field} ni {similarity}, chini ya {minimum}",
        "majina na tarehe ya kuzaliwa ya utambulisho wa muda si ushahidi",
        "hakuna kitambulisho kilichothibitishwa kinachoshirikiwa, kwa hiyo mtu lazima aamue",
        "ni {percent}% tu ya ushahidi uliopo",
    ],
};

const SV: Words = Words {
    fields: ["förnamn", "efternamn", "födelsedatum"],
    texts: [
        "olika verifierade nationella hälsonummer",
        "samma nationella hälsonummer men olika födelsedatum",
        "samma nationella hälsonummer men olika namn",
        "olika verifierade IHI",
        "samma IHI men olika födelsedatum",
        "samma IHI men olika namn",
        "namnen låter lika men stavas olika",
        "för- och efternamn verkar ha bytt plats",
        "en post har ett förnamn som den andra saknar",
        "{field} saknas för att bekräfta länken",
        "likheten för {field} är {similarity}, under {minimum}",
        "en tillfällig identitets namn och födelsedatum är inte bevis",
        "ingen verifierad identifierare delas, så en person måste avgöra",
        "bara {percent} % av underlaget finns",
    ],
};

const NL: Words = Words {
    fields: ["voornaam", "achternaam", "geboortedatum"],
    texts: [
        "verschillende geverifieerde nationale gezondheidsnummers",
        "hetzelfde nationale gezondheidsnummer maar verschillende geboortedata",
        "hetzelfde nationale gezondheidsnummer maar verschillende namen",
        "verschillende geverifieerde IHI's",
        "hetzelfde IHI maar verschillende geboortedata",
        "hetzelfde IHI maar verschillende namen",
        "de namen klinken hetzelfde maar worden anders gespeld",
        "voor- en achternaam lijken verwisseld",
        "één dossier heeft een voornaam die het andere mist",
        "{field} niet beschikbaar om de koppeling te bevestigen",
        "gelijkenis van {field} {similarity}, onder {minimum}",
        "de namen en geboortedatum van een tijdelijke identiteit zijn geen bewijs",
        "er is geen geverifieerde identificatie gedeeld, dus een persoon moet beslissen",
        "slechts {percent}% van het bewijs is aanwezig",
    ],
};

const VI: Words = Words {
    fields: ["tên", "họ", "ngày sinh"],
    texts: [
        "các số y tế quốc gia đã xác minh khác nhau",
        "cùng số y tế quốc gia nhưng ngày sinh khác nhau",
        "cùng số y tế quốc gia nhưng tên khác nhau",
        "các IHI đã xác minh khác nhau",
        "cùng IHI nhưng ngày sinh khác nhau",
        "cùng IHI nhưng tên khác nhau",
        "các tên nghe giống nhau nhưng viết khác nhau",
        "tên và họ dường như bị đổi chỗ",
        "một hồ sơ có tên mà hồ sơ kia không có",
        "không có {field} để xác nhận liên kết",
        "độ tương đồng của {field} là {similarity}, thấp hơn {minimum}",
        "tên và ngày sinh của danh tính tạm thời không phải là bằng chứng",
        "không có định danh đã xác minh nào dùng chung, nên phải do một người quyết định",
        "chỉ có {percent}% bằng chứng",
    ],
};

const DE: Words = Words {
    fields: ["Vorname", "Nachname", "Geburtsdatum"],
    texts: [
        "unterschiedliche verifizierte nationale Gesundheitsnummern",
        "dieselbe nationale Gesundheitsnummer, aber unterschiedliche Geburtsdaten",
        "dieselbe nationale Gesundheitsnummer, aber unterschiedliche Namen",
        "unterschiedliche verifizierte IHIs",
        "dieselbe IHI, aber unterschiedliche Geburtsdaten",
        "dieselbe IHI, aber unterschiedliche Namen",
        "die Namen klingen ähnlich, werden aber unterschiedlich geschrieben",
        "Vor- und Nachname scheinen vertauscht zu sein",
        "ein Datensatz hat einen Vornamen, den der andere nicht hat",
        "{field}: nicht verfügbar, um die Verknüpfung zu bestätigen",
        "Ähnlichkeit bei {field}: {similarity}, unter {minimum}",
        "Name und Geburtsdatum einer vorläufigen Identität sind kein Beleg",
        "keine verifizierte Kennung wird geteilt, daher muss eine Person entscheiden",
        "nur {percent} % der Belege sind vorhanden",
    ],
};

const PT: Words = Words {
    fields: ["nome", "sobrenome", "data de nascimento"],
    texts: [
        "números nacionais de saúde verificados diferentes",
        "mesmo número nacional de saúde, mas datas de nascimento diferentes",
        "mesmo número nacional de saúde, mas nomes diferentes",
        "IHIs verificados diferentes",
        "mesmo IHI, mas datas de nascimento diferentes",
        "mesmo IHI, mas nomes diferentes",
        "os nomes têm som parecido, mas são escritos de forma diferente",
        "o nome e o sobrenome parecem estar trocados",
        "um registro tem um nome que o outro não tem",
        "{field}: não disponível para confirmar o vínculo",
        "similaridade de {field}: {similarity}, abaixo de {minimum}",
        "os nomes e a data de nascimento de uma identidade temporária não são evidência",
        "nenhum identificador verificado é compartilhado, então uma pessoa precisa decidir",
        "apenas {percent}% das evidências estão presentes",
    ],
};

const PT_PT: Words = Words {
    fields: ["nome próprio", "apelido", "data de nascimento"],
    texts: [
        "números nacionais de saúde verificados diferentes",
        "mesmo número nacional de saúde, mas datas de nascimento diferentes",
        "mesmo número nacional de saúde, mas nomes diferentes",
        "IHIs verificados diferentes",
        "mesmo IHI, mas datas de nascimento diferentes",
        "mesmo IHI, mas nomes diferentes",
        "os nomes têm som parecido, mas escrevem-se de forma diferente",
        "o nome próprio e o apelido parecem estar trocados",
        "um registo tem um nome próprio que o outro não tem",
        "{field}: não disponível para confirmar a ligação",
        "semelhança de {field}: {similarity}, abaixo de {minimum}",
        "os nomes e a data de nascimento de uma identidade temporária não são prova",
        "nenhum identificador verificado é partilhado, pelo que uma pessoa tem de decidir",
        "apenas {percent}% das provas estão presentes",
    ],
};

const UR: Words = Words {
    fields: ["پہلا نام", "خاندانی نام", "تاریخِ پیدائش"],
    texts: [
        "تصدیق شدہ قومی صحت نمبر مختلف ہیں",
        "قومی صحت نمبر ایک ہی ہے مگر تاریخِ پیدائش مختلف ہیں",
        "قومی صحت نمبر ایک ہی ہے مگر نام مختلف ہیں",
        "تصدیق شدہ IHI مختلف ہیں",
        "IHI ایک ہی ہے مگر تاریخِ پیدائش مختلف ہیں",
        "IHI ایک ہی ہے مگر نام مختلف ہیں",
        "نام سننے میں ملتے جلتے ہیں مگر ہجے مختلف ہیں",
        "پہلا نام اور خاندانی نام آپس میں بدلے ہوئے لگتے ہیں",
        "ایک ریکارڈ میں ایسا پہلا نام ہے جو دوسرے میں نہیں",
        "رابطے کی تصدیق کے لیے {field} دستیاب نہیں",
        "{field} کی مشابہت {similarity} ہے، جو {minimum} سے کم ہے",
        "عارضی شناخت کے نام اور تاریخِ پیدائش ثبوت نہیں ہیں",
        "کوئی تصدیق شدہ شناخت کنندہ مشترک نہیں، اس لیے کسی شخص کو فیصلہ کرنا ہوگا",
        "ثبوت کا صرف {percent}% موجود ہے",
    ],
};

const DA: Words = Words {
    fields: ["fornavn", "efternavn", "fødselsdato"],
    texts: [
        "forskellige verificerede nationale sundhedsnumre",
        "samme nationale sundhedsnummer, men forskellige fødselsdatoer",
        "samme nationale sundhedsnummer, men forskellige navne",
        "forskellige verificerede IHI'er",
        "samme IHI, men forskellige fødselsdatoer",
        "samme IHI, men forskellige navne",
        "navnene lyder ens, men staves forskelligt",
        "for- og efternavn ser ud til at være byttet om",
        "den ene post har et fornavn, som den anden mangler",
        "{field}: mangler, så koblingen ikke kan bekræftes",
        "ligheden for {field} er {similarity}, under {minimum}",
        "en midlertidig identitets navne og fødselsdato er ikke bevis",
        "ingen verificeret identifikator er fælles, så en person må afgøre det",
        "kun {percent} % af beviserne er til stede",
    ],
};

const IT: Words = Words {
    fields: ["nome", "cognome", "data di nascita"],
    texts: [
        "numeri sanitari nazionali verificati diversi",
        "stesso numero sanitario nazionale ma date di nascita diverse",
        "stesso numero sanitario nazionale ma nomi diversi",
        "IHI verificati diversi",
        "stesso IHI ma date di nascita diverse",
        "stesso IHI ma nomi diversi",
        "i nomi suonano simili ma si scrivono in modo diverso",
        "nome e cognome sembrano scambiati",
        "un record ha un nome che l'altro non ha",
        "{field}: non disponibile per confermare il collegamento",
        "somiglianza di {field}: {similarity}, inferiore a {minimum}",
        "nomi e data di nascita di un'identità temporanea non sono una prova",
        "nessun identificativo verificato è condiviso, quindi deve decidere una persona",
        "è presente solo il {percent}% delle prove",
    ],
};

/// The table for `locale`: its own if it has one, else its language's, else English. Case and `_`
/// are forgiven; a locale of no known language reads English.
pub(crate) fn words(locale: &str) -> &'static Words {
    let l = locale.trim().to_ascii_lowercase().replace('_', "-");
    match l.as_str() {
        "zh-tw" => return &ZH_TW,
        "pt-pt" => return &PT_PT,
        _ => {}
    }
    match l.split('-').next().unwrap_or("") {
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
        _ => &EN,
    }
}

impl ConflictCode {
    /// The sentence for this reason in `locale` (see [`LOCALES`]); English for a locale not known.
    /// Machine-written, not reviewed by a speaker. In English it equals [`ConflictCode::message`].
    #[must_use]
    pub fn message_in(&self, locale: &str) -> String {
        let w = words(locale);
        let field = |f: &GuardField| {
            w.fields[match f {
                GuardField::GivenName => 0,
                GuardField::FamilyName => 1,
                GuardField::BirthDate => 2,
            }]
        };
        let (i, slots): (usize, Vec<(&str, String)>) = match self {
            Self::DifferentNationalNumbers => (0, vec![]),
            Self::SameNationalNumberDifferentBirthDates => (1, vec![]),
            Self::SameNationalNumberDifferentNames => (2, vec![]),
            Self::DifferentIhis => (3, vec![]),
            Self::SameIhiDifferentBirthDates => (4, vec![]),
            Self::SameIhiDifferentNames => (5, vec![]),
            Self::NamesSoundAlike => (6, vec![]),
            Self::NamesSwapped => (7, vec![]),
            Self::ExtraGivenName => (8, vec![]),
            Self::FieldUnavailable { field: f } => (9, vec![("{field}", field(f).to_string())]),
            Self::FieldBelowMinimum {
                field: f,
                similarity,
                minimum,
            } => (
                10,
                vec![
                    ("{field}", field(f).to_string()),
                    ("{similarity}", format!("{similarity:.2}")),
                    ("{minimum}", format!("{minimum:.2}")),
                ],
            ),
            Self::TemporaryIdentity => (11, vec![]),
            Self::NoSharedIdentifier => (12, vec![]),
            Self::EvidenceThin { percent_present } => {
                (13, vec![("{percent}", format!("{percent_present:.0}"))])
            }
        };
        let mut text = w.texts[i].to_string();
        for (slot, value) in slots {
            text = text.replace(slot, &value);
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One of each variant, so every sentence is reached.
    fn every_code() -> Vec<ConflictCode> {
        vec![
            ConflictCode::DifferentNationalNumbers,
            ConflictCode::SameNationalNumberDifferentBirthDates,
            ConflictCode::SameNationalNumberDifferentNames,
            ConflictCode::DifferentIhis,
            ConflictCode::SameIhiDifferentBirthDates,
            ConflictCode::SameIhiDifferentNames,
            ConflictCode::NamesSoundAlike,
            ConflictCode::NamesSwapped,
            ConflictCode::ExtraGivenName,
            ConflictCode::FieldUnavailable {
                field: GuardField::BirthDate,
            },
            ConflictCode::FieldBelowMinimum {
                field: GuardField::FamilyName,
                similarity: 0.5,
                minimum: 0.85,
            },
            ConflictCode::TemporaryIdentity,
            ConflictCode::NoSharedIdentifier,
            ConflictCode::EvidenceThin {
                percent_present: 40.0,
            },
        ]
    }

    #[test]
    fn english_is_the_same_words_as_message() {
        for c in every_code() {
            assert_eq!(c.message_in("en-001"), c.message(), "{c:?}");
            assert_eq!(c.message_in("en-gb"), c.message());
        }
    }

    #[test]
    fn every_locale_answers_every_code_with_no_slot_left_and_not_in_english() {
        let english: Vec<String> = every_code().iter().map(|c| c.message()).collect();
        for locale in LOCALES {
            let language = locale.split('-').next().unwrap();
            for (c, en) in every_code().iter().zip(&english) {
                let text = c.message_in(locale);
                assert!(!text.trim().is_empty(), "{locale} {c:?}");
                assert!(
                    !text.contains('{') && !text.contains('}'),
                    "{locale}: {text}"
                );
                if language != "en" {
                    assert_ne!(&text, en, "{locale} {c:?} is English");
                }
            }
        }
    }

    #[test]
    fn numbers_are_kept_in_every_locale() {
        for locale in LOCALES {
            let below = ConflictCode::FieldBelowMinimum {
                field: GuardField::GivenName,
                similarity: 0.5,
                minimum: 0.85,
            };
            let t = below.message_in(locale);
            assert!(t.contains("0.50") && t.contains("0.85"), "{locale}: {t}");
            let thin = ConflictCode::EvidenceThin {
                percent_present: 40.0,
            };
            assert!(thin.message_in(locale).contains("40"), "{locale}");
        }
    }

    #[test]
    fn a_region_reads_its_language_and_two_have_their_own() {
        let c = ConflictCode::NamesSwapped;
        assert_eq!(c.message_in("fr-ca"), c.message_in("fr-001"));
        assert_eq!(c.message_in("PT_br"), c.message_in("pt-001"));
        assert_ne!(c.message_in("zh-tw"), c.message_in("zh-cn"));
        assert_ne!(c.message_in("pt-pt"), c.message_in("pt-br"));
        assert_eq!(c.message_in("xx-yy"), c.message());
        assert_eq!(c.message_in(""), c.message());
    }

    #[test]
    fn the_list_has_52_distinct_locales() {
        let mut l = LOCALES.to_vec();
        l.sort_unstable();
        l.dedup();
        assert_eq!(l.len(), 52);
    }
}
