//! The service's fixed sentences in the 52 locales of the clinician UI (WL-9, first slice).
//!
//! **Every table here is machine-written and has not been reviewed by a speaker.** Nothing in this
//! crate may call one reviewed; the review record is `governance/translation-review.md` at the
//! repository root. The codes beside a message (`error_codes`, `conflict_codes`, `code`) are
//! language-neutral and are never translated.
//!
//! The catalogue holds 52 sentences the service builds from fixed wording ([`ENGLISH`]). A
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
    body::{Body, Bytes, HttpBody},
    extract::Request,
    http::{HeaderValue, header},
    middleware::Next,
    response::Response,
};
use futures_util::{StreamExt, stream};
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
pub const COUNT: usize = 52;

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
    "at least one name with a family name is required",
    "National health number is a placeholder (ten copies of one digit), not an issued number",
    "National health number fails the modulus 11 check",
    "an identifier needs a system and a value",
    "there is no value and no reason for none",
    "a value and a reason for having none cannot both be given",
    "the value is not a finite number",
    "a value needs a unit",
    "the critical range must lie outside the reference range",
    "a date in this reading is outside the range the record can hold",
    "the measured time is before the patient's birth date",
    "the substance is required",
    "the substance must be up to 200 characters, without control characters",
    "the code system must be a URI (http, https or urn)",
    "the code must be 1 to 64 characters",
    "the reaction must be up to 500 characters",
    "onset must be YYYY, YYYY-MM or YYYY-MM-DD",
    "a proxy needs proxy terms: basis, scopes and an expiry",
    "proxy terms belong to a proxy relationship only",
    "subject must be the person's token sub (1 to 200 characters)",
    "period: the start is after the end",
    "a proxy cannot record their own authority",
    "at least one scope is required",
    "the expiry must be after the time it is recorded",
    "the expiry is further away than the longest term allowed",
    "it cannot be revoked before it was recorded",
    "the photo is empty",
    "an observation has neither a value with a unit nor a reason",
    "checkpoint_id and checkpoint_digest go together",
    "format must be csv or ndjson",
    "the message must not be blank",
    "a hand match names the referral",
    "a dismissal names no referral",
    "how is matched or dismissed",
    "already reviewed",
    "already resolved",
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
    "至少需要一个带姓氏的姓名",
    "国家健康号码是占位符（同一数字重复十次），不是已签发的号码",
    "国家健康号码未通过模 11 校验",
    "标识符需要体系和值",
    "既没有值，也没有说明为何没有值的原因",
    "不能同时给出值和无值的原因",
    "该值不是有限数",
    "有值就需要单位",
    "危急范围必须位于参考范围之外",
    "本次读数中有日期超出记录所能容纳的范围",
    "测量时间早于患者的出生日期",
    "必须提供致敏物质",
    "致敏物质最多 200 个字符，且不得含控制字符",
    "编码体系必须是 URI（http、https 或 urn）",
    "编码必须为 1 到 64 个字符",
    "反应描述最多 500 个字符",
    "起病时间必须是 YYYY、YYYY-MM 或 YYYY-MM-DD",
    "代理人需要代理条款：依据、范围和到期时间",
    "代理条款只属于代理关系",
    "主体必须是此人令牌的 sub（1 到 200 个字符）",
    "期间：开始时间晚于结束时间",
    "代理人不能记录自己的授权",
    "至少需要一个范围",
    "到期时间必须晚于记录时间",
    "到期时间超出了允许的最长期限",
    "撤销时间不能早于记录时间",
    "照片是空的",
    "观测既没有带单位的值，也没有原因",
    "checkpoint_id 和 checkpoint_digest 必须一起提供",
    "format 必须是 csv 或 ndjson",
    "消息不能为空",
    "手动匹配必须指明转诊",
    "驳回不能指明转诊",
    "how 必须是 matched 或 dismissed",
    "已审核",
    "已处理",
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
    "至少需要一個帶姓氏的姓名",
    "國家健康號碼是佔位符（同一數字重複十次），不是已核發的號碼",
    "國家健康號碼未通過模 11 檢查",
    "識別碼需要體系和值",
    "既沒有值，也沒有說明為何沒有值的原因",
    "不能同時給出值和無值的原因",
    "該值不是有限數",
    "有值就需要單位",
    "危急範圍必須位於參考範圍之外",
    "本次讀數中有日期超出紀錄所能容納的範圍",
    "測量時間早於病人的出生日期",
    "必須提供致敏物質",
    "致敏物質最多 200 個字元，且不得含控制字元",
    "編碼體系必須是 URI（http、https 或 urn）",
    "編碼必須為 1 到 64 個字元",
    "反應描述最多 500 個字元",
    "發病時間必須是 YYYY、YYYY-MM 或 YYYY-MM-DD",
    "代理人需要代理條款：依據、範圍和到期時間",
    "代理條款只屬於代理關係",
    "主體必須是此人權杖的 sub（1 到 200 個字元）",
    "期間：開始時間晚於結束時間",
    "代理人不能記錄自己的授權",
    "至少需要一個範圍",
    "到期時間必須晚於記錄時間",
    "到期時間超出了允許的最長期限",
    "撤銷時間不能早於記錄時間",
    "照片是空的",
    "觀測既沒有帶單位的值，也沒有原因",
    "checkpoint_id 和 checkpoint_digest 必須一起提供",
    "format 必須是 csv 或 ndjson",
    "訊息不能為空",
    "手動比對必須指明轉診",
    "駁回不能指明轉診",
    "how 必須是 matched 或 dismissed",
    "已審核",
    "已處理",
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
    "परिवार के नाम वाला कम से कम एक नाम आवश्यक है",
    "राष्ट्रीय स्वास्थ्य संख्या एक प्लेसहोल्डर है (एक ही अंक की दस प्रतियाँ), जारी की गई संख्या नहीं",
    "राष्ट्रीय स्वास्थ्य संख्या मॉड्यूलस 11 जाँच में विफल है",
    "पहचानकर्ता को एक प्रणाली और एक मान चाहिए",
    "न कोई मान है और न मान न होने का कारण",
    "मान और मान न होने का कारण दोनों एक साथ नहीं दिए जा सकते",
    "यह मान परिमित संख्या नहीं है",
    "मान के साथ इकाई चाहिए",
    "गंभीर सीमा संदर्भ सीमा के बाहर होनी चाहिए",
    "इस माप की कोई तिथि उस सीमा से बाहर है जिसे रिकॉर्ड रख सकता है",
    "मापन का समय रोगी की जन्म-तिथि से पहले है",
    "पदार्थ का नाम आवश्यक है",
    "पदार्थ का नाम अधिकतम 200 वर्णों का होना चाहिए, नियंत्रण वर्णों के बिना",
    "कोड प्रणाली एक URI होनी चाहिए (http, https या urn)",
    "कोड 1 से 64 वर्णों का होना चाहिए",
    "प्रतिक्रिया अधिकतम 500 वर्णों की होनी चाहिए",
    "आरंभ YYYY, YYYY-MM या YYYY-MM-DD रूप में होना चाहिए",
    "प्रतिनिधि को प्रतिनिधि-शर्तें चाहिए: आधार, दायरे और समाप्ति",
    "प्रतिनिधि-शर्तें केवल प्रतिनिधि संबंध की होती हैं",
    "विषय व्यक्ति के टोकन का sub होना चाहिए (1 से 200 वर्ण)",
    "अवधि: आरंभ समाप्ति के बाद है",
    "प्रतिनिधि अपना स्वयं का अधिकार दर्ज नहीं कर सकता",
    "कम से कम एक दायरा आवश्यक है",
    "समाप्ति उस समय के बाद की होनी चाहिए जब इसे दर्ज किया गया",
    "समाप्ति अनुमत सबसे लंबी अवधि से भी आगे है",
    "इसे दर्ज किए जाने से पहले रद्द नहीं किया जा सकता",
    "फ़ोटो खाली है",
    "किसी प्रेक्षण में न इकाई वाला मान है और न कोई कारण",
    "checkpoint_id और checkpoint_digest साथ-साथ दिए जाते हैं",
    "format csv या ndjson होना चाहिए",
    "संदेश खाली नहीं होना चाहिए",
    "हाथ से मिलान में रेफ़रल का नाम होना चाहिए",
    "खारिज करने में कोई रेफ़रल नहीं होना चाहिए",
    "how matched या dismissed होना चाहिए",
    "पहले ही समीक्षा हो चुकी है",
    "पहले ही सुलझाया जा चुका है",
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
    "mae angen o leiaf un enw gyda chyfenw",
    "mae'r rhif iechyd cenedlaethol yn ddalfan (deg copi o un digid), nid rhif a gyhoeddwyd",
    "nid yw'r rhif iechyd cenedlaethol yn pasio'r gwiriad modwlws 11",
    "mae angen system a gwerth ar ddynodwr",
    "nid oes gwerth ac nid oes rheswm dros fod hebddo",
    "ni ellir rhoi gwerth a rheswm dros fod hebddo gyda'i gilydd",
    "nid yw'r gwerth yn rhif meidraidd",
    "mae angen uned ar werth",
    "rhaid i'r amrediad critigol fod y tu allan i'r amrediad cyfeirio",
    "mae dyddiad yn y darlleniad hwn y tu allan i'r amrediad y gall y cofnod ei ddal",
    "mae'r amser mesur cyn dyddiad geni'r claf",
    "mae angen y sylwedd",
    "rhaid i'r sylwedd fod hyd at 200 nod, heb nodau rheoli",
    "rhaid i'r system godau fod yn URI (http, https neu urn)",
    "rhaid i'r cod fod rhwng 1 a 64 nod",
    "rhaid i'r adwaith fod hyd at 500 nod",
    "rhaid i'r dechreuad fod yn YYYY, YYYY-MM neu YYYY-MM-DD",
    "mae angen telerau dirprwy ar ddirprwy: sail, cwmpasau a dyddiad terfyn",
    "mae telerau dirprwy yn perthyn i berthynas ddirprwy yn unig",
    "rhaid i'r pwnc fod yn sub tocyn y person (1 i 200 nod)",
    "cyfnod: mae'r dechrau ar ôl y diwedd",
    "ni all dirprwy gofnodi ei awdurdod ei hun",
    "mae angen o leiaf un cwmpas",
    "rhaid i'r dyddiad terfyn fod ar ôl yr amser y caiff ei gofnodi",
    "mae'r dyddiad terfyn yn bellach i ffwrdd na'r tymor hiraf a ganiateir",
    "ni ellir ei ddirymu cyn iddo gael ei gofnodi",
    "mae'r llun yn wag",
    "nid oes gan arsylwad werth ag uned na rheswm",
    "mae checkpoint_id a checkpoint_digest yn mynd gyda'i gilydd",
    "rhaid i format fod yn csv neu ndjson",
    "rhaid i'r neges beidio â bod yn wag",
    "mae paru â llaw yn enwi'r atgyfeiriad",
    "nid yw gwrthod yn enwi atgyfeiriad",
    "rhaid i how fod yn matched neu dismissed",
    "adolygwyd eisoes",
    "datryswyd eisoes",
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
    "يلزم اسم واحد على الأقل مع اسم عائلة",
    "الرقم الصحي الوطني عنصر نائب (عشر نسخ من رقم واحد) وليس رقمًا صادرًا",
    "الرقم الصحي الوطني لا يجتاز فحص المقياس 11",
    "يحتاج المعرّف إلى نظام وقيمة",
    "لا توجد قيمة ولا سبب لغيابها",
    "لا يمكن إعطاء قيمة وسبب لغيابها معًا",
    "القيمة ليست عددًا منتهيًا",
    "تحتاج القيمة إلى وحدة",
    "يجب أن يقع النطاق الحرج خارج النطاق المرجعي",
    "تاريخ في هذه القراءة خارج النطاق الذي يستطيع السجل حمله",
    "وقت القياس يسبق تاريخ ميلاد المريض",
    "المادة مطلوبة",
    "يجب ألا تزيد المادة على 200 حرف وبلا أحرف تحكم",
    "يجب أن يكون نظام الترميز URI (http أو https أو urn)",
    "يجب أن يتراوح الرمز بين 1 و64 حرفًا",
    "يجب ألا يزيد التفاعل على 500 حرف",
    "يجب أن يكون البدء بصيغة YYYY أو YYYY-MM أو YYYY-MM-DD",
    "يحتاج الوكيل إلى شروط الوكالة: الأساس والنطاقات وتاريخ الانتهاء",
    "شروط الوكالة تخص علاقة الوكالة وحدها",
    "يجب أن يكون الموضوع هو sub في رمز الشخص (من 1 إلى 200 حرف)",
    "الفترة: البداية بعد النهاية",
    "لا يستطيع الوكيل تسجيل سلطته بنفسه",
    "يلزم نطاق واحد على الأقل",
    "يجب أن يكون الانتهاء بعد وقت تسجيله",
    "الانتهاء أبعد من أطول مدة مسموح بها",
    "لا يمكن إلغاؤه قبل تسجيله",
    "الصورة فارغة",
    "ليس للملاحظة قيمة ذات وحدة ولا سبب",
    "يأتي checkpoint_id و checkpoint_digest معًا",
    "يجب أن يكون format هو csv أو ndjson",
    "يجب ألا تكون الرسالة فارغة",
    "المطابقة اليدوية تسمّي الإحالة",
    "الرفض لا يسمّي إحالة",
    "يجب أن يكون how هو matched أو dismissed",
    "روجع من قبل",
    "حُلّ من قبل",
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
    "se requiere al menos un nombre con apellido",
    "el número nacional de salud es un marcador de posición (diez copias de un dígito), no un número emitido",
    "el número nacional de salud no supera la comprobación del módulo 11",
    "un identificador necesita un sistema y un valor",
    "no hay valor ni motivo de su ausencia",
    "no se pueden dar a la vez un valor y un motivo para no tenerlo",
    "el valor no es un número finito",
    "un valor necesita una unidad",
    "el rango crítico debe quedar fuera del rango de referencia",
    "una fecha de esta lectura está fuera del rango que el registro puede contener",
    "la hora de la medición es anterior a la fecha de nacimiento del paciente",
    "la sustancia es obligatoria",
    "la sustancia debe tener hasta 200 caracteres, sin caracteres de control",
    "el sistema de códigos debe ser un URI (http, https o urn)",
    "el código debe tener de 1 a 64 caracteres",
    "la reacción debe tener hasta 500 caracteres",
    "el inicio debe ser YYYY, YYYY-MM o YYYY-MM-DD",
    "un representante necesita condiciones de representación: base, ámbitos y caducidad",
    "las condiciones de representación pertenecen solo a una relación de representación",
    "el sujeto debe ser el sub del token de la persona (de 1 a 200 caracteres)",
    "período: el inicio es posterior al fin",
    "un representante no puede registrar su propia autoridad",
    "se requiere al menos un ámbito",
    "la caducidad debe ser posterior al momento en que se registra",
    "la caducidad queda más lejos que el plazo máximo permitido",
    "no se puede revocar antes de haberse registrado",
    "la foto está vacía",
    "una observación no tiene ni un valor con unidad ni un motivo",
    "checkpoint_id y checkpoint_digest van juntos",
    "format debe ser csv o ndjson",
    "el mensaje no debe estar en blanco",
    "una coincidencia manual nombra la derivación",
    "un descarte no nombra ninguna derivación",
    "how debe ser matched o dismissed",
    "ya revisado",
    "ya resuelto",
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
    "au moins un nom avec un nom de famille est requis",
    "le numéro national de santé est un espace réservé (dix copies d'un chiffre), pas un numéro délivré",
    "le numéro national de santé échoue au contrôle modulo 11",
    "un identifiant a besoin d'un système et d'une valeur",
    "il n'y a ni valeur ni motif d'absence",
    "une valeur et un motif d'absence ne peuvent pas être donnés ensemble",
    "la valeur n'est pas un nombre fini",
    "une valeur a besoin d'une unité",
    "la plage critique doit se situer en dehors de la plage de référence",
    "une date de cette mesure est en dehors de la plage que le dossier peut contenir",
    "l'heure de la mesure précède la date de naissance du patient",
    "la substance est obligatoire",
    "la substance doit comporter au plus 200 caractères, sans caractères de contrôle",
    "le système de codes doit être un URI (http, https ou urn)",
    "le code doit comporter de 1 à 64 caractères",
    "la réaction doit comporter au plus 500 caractères",
    "le début doit être au format YYYY, YYYY-MM ou YYYY-MM-DD",
    "un mandataire a besoin de conditions de mandat : fondement, périmètres et expiration",
    "les conditions de mandat n'appartiennent qu'à une relation de mandat",
    "le sujet doit être le sub du jeton de la personne (de 1 à 200 caractères)",
    "période : le début est postérieur à la fin",
    "un mandataire ne peut pas enregistrer sa propre autorité",
    "au moins un périmètre est requis",
    "l'expiration doit être postérieure au moment de l'enregistrement",
    "l'expiration est plus lointaine que la durée maximale autorisée",
    "il ne peut pas être révoqué avant d'avoir été enregistré",
    "la photo est vide",
    "une observation n'a ni valeur avec unité ni motif",
    "checkpoint_id et checkpoint_digest vont ensemble",
    "format doit être csv ou ndjson",
    "le message ne doit pas être vide",
    "un rapprochement manuel nomme l'adressage",
    "un rejet ne nomme aucun adressage",
    "how doit être matched ou dismissed",
    "déjà examiné",
    "déjà résolu",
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
    "требуется хотя бы одно имя с фамилией",
    "национальный номер здравоохранения — это заполнитель (десять копий одной цифры), а не выданный номер",
    "национальный номер здравоохранения не проходит проверку по модулю 11",
    "идентификатору нужны система и значение",
    "нет ни значения, ни причины его отсутствия",
    "значение и причину его отсутствия нельзя указывать одновременно",
    "значение не является конечным числом",
    "значению нужна единица измерения",
    "критический диапазон должен лежать вне референсного диапазона",
    "дата в этом показании выходит за диапазон, который может хранить запись",
    "время измерения раньше даты рождения пациента",
    "вещество обязательно",
    "вещество должно содержать не более 200 символов, без управляющих символов",
    "система кодов должна быть URI (http, https или urn)",
    "код должен содержать от 1 до 64 символов",
    "реакция должна содержать не более 500 символов",
    "начало должно быть в виде YYYY, YYYY-MM или YYYY-MM-DD",
    "представителю нужны условия представительства: основание, области и срок действия",
    "условия представительства относятся только к отношению представительства",
    "субъект должен быть sub токена этого лица (от 1 до 200 символов)",
    "период: начало позже конца",
    "представитель не может записать собственные полномочия",
    "требуется хотя бы одна область",
    "срок действия должен быть позже времени записи",
    "срок действия дальше, чем допустимый наибольший срок",
    "нельзя отозвать до того, как оно было записано",
    "фото пустое",
    "у наблюдения нет ни значения с единицей, ни причины",
    "checkpoint_id и checkpoint_digest указываются вместе",
    "format должен быть csv или ndjson",
    "сообщение не должно быть пустым",
    "ручное сопоставление называет направление",
    "отклонение не называет направления",
    "how должен быть matched или dismissed",
    "уже рассмотрено",
    "уже решено",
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
    "পারিবারিক নামসহ অন্তত একটি নাম প্রয়োজন",
    "জাতীয় স্বাস্থ্য নম্বর একটি স্থানধারক (একটি অঙ্কের দশটি প্রতিলিপি), ইস্যু করা নম্বর নয়",
    "জাতীয় স্বাস্থ্য নম্বর মডুলাস 11 পরীক্ষায় ব্যর্থ",
    "শনাক্তকারীর একটি ব্যবস্থা ও একটি মান প্রয়োজন",
    "কোনো মান নেই এবং মান না থাকার কোনো কারণও নেই",
    "মান এবং মান না থাকার কারণ একসঙ্গে দেওয়া যায় না",
    "মানটি সসীম সংখ্যা নয়",
    "মানের জন্য একটি একক প্রয়োজন",
    "সংকটজনক পরিসর রেফারেন্স পরিসরের বাইরে হতে হবে",
    "এই পাঠের একটি তারিখ নথি যে পরিসর ধারণ করতে পারে তার বাইরে",
    "পরিমাপের সময় রোগীর জন্মতারিখের আগে",
    "পদার্থ প্রয়োজন",
    "পদার্থ সর্বোচ্চ 200 অক্ষরের হতে হবে, নিয়ন্ত্রণ অক্ষর ছাড়া",
    "কোড ব্যবস্থা একটি URI হতে হবে (http, https বা urn)",
    "কোড 1 থেকে 64 অক্ষরের হতে হবে",
    "প্রতিক্রিয়া সর্বোচ্চ 500 অক্ষরের হতে হবে",
    "শুরু YYYY, YYYY-MM বা YYYY-MM-DD হতে হবে",
    "প্রতিনিধির প্রতিনিধিত্বের শর্ত প্রয়োজন: ভিত্তি, পরিসর ও মেয়াদ",
    "প্রতিনিধিত্বের শর্ত শুধু প্রতিনিধি সম্পর্কের",
    "বিষয় অবশ্যই ব্যক্তির টোকেনের sub হতে হবে (1 থেকে 200 অক্ষর)",
    "সময়কাল: শুরু শেষের পরে",
    "প্রতিনিধি নিজের কর্তৃত্ব নিজে নথিভুক্ত করতে পারেন না",
    "অন্তত একটি পরিসর প্রয়োজন",
    "মেয়াদ নথিভুক্ত করার সময়ের পরে হতে হবে",
    "মেয়াদ অনুমোদিত দীর্ঘতম সময়ের চেয়েও দূরে",
    "নথিভুক্ত হওয়ার আগে এটি প্রত্যাহার করা যায় না",
    "ছবিটি খালি",
    "একটি পর্যবেক্ষণে এককসহ কোনো মান নেই, কারণও নেই",
    "checkpoint_id ও checkpoint_digest একসঙ্গে যায়",
    "format অবশ্যই csv বা ndjson হতে হবে",
    "বার্তা ফাঁকা হতে পারবে না",
    "হাতে মেলানোয় রেফারালের নাম থাকতে হবে",
    "খারিজে কোনো রেফারালের নাম থাকে না",
    "how অবশ্যই matched বা dismissed হতে হবে",
    "ইতিমধ্যে পর্যালোচিত",
    "ইতিমধ্যে সমাধান হয়েছে",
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
    "diperlukan setidaknya satu nama dengan nama keluarga",
    "nomor kesehatan nasional hanyalah penampung (sepuluh salinan satu digit), bukan nomor yang diterbitkan",
    "nomor kesehatan nasional gagal pada pemeriksaan modulus 11",
    "pengenal memerlukan sistem dan nilai",
    "tidak ada nilai dan tidak ada alasan ketiadaannya",
    "nilai dan alasan tidak adanya nilai tidak boleh diberikan bersamaan",
    "nilainya bukan bilangan terhingga",
    "nilai memerlukan satuan",
    "rentang kritis harus berada di luar rentang rujukan",
    "ada tanggal dalam pembacaan ini yang di luar rentang yang dapat ditampung catatan",
    "waktu pengukuran sebelum tanggal lahir pasien",
    "zat wajib diisi",
    "zat paling banyak 200 karakter, tanpa karakter kontrol",
    "sistem kode harus berupa URI (http, https atau urn)",
    "kode harus 1 sampai 64 karakter",
    "reaksi paling banyak 500 karakter",
    "awal harus berupa YYYY, YYYY-MM atau YYYY-MM-DD",
    "seorang wali memerlukan ketentuan perwalian: dasar, lingkup, dan masa berlaku",
    "ketentuan perwalian hanya milik hubungan perwalian",
    "subjek harus berupa sub token orang tersebut (1 sampai 200 karakter)",
    "periode: awal berada setelah akhir",
    "seorang wali tidak dapat mencatat kewenangannya sendiri",
    "diperlukan setidaknya satu lingkup",
    "masa berlaku harus setelah waktu pencatatannya",
    "masa berlaku lebih jauh daripada jangka terpanjang yang diizinkan",
    "tidak dapat dicabut sebelum dicatat",
    "fotonya kosong",
    "sebuah observasi tidak memiliki nilai bersatuan maupun alasan",
    "checkpoint_id dan checkpoint_digest harus bersama",
    "format harus csv atau ndjson",
    "pesan tidak boleh kosong",
    "pencocokan manual menyebutkan rujukan",
    "penolakan tidak menyebutkan rujukan",
    "how harus matched atau dismissed",
    "sudah ditinjau",
    "sudah diselesaikan",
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
    "姓を持つ氏名が少なくとも 1 つ必要です",
    "国民健康番号はプレースホルダー（1 桁の数字を 10 個並べたもの）で、発行された番号ではありません",
    "国民健康番号がモジュラス 11 の検査に通りません",
    "識別子にはシステムと値が必要です",
    "値も、値がない理由もありません",
    "値と値がない理由を同時に指定することはできません",
    "値が有限の数ではありません",
    "値には単位が必要です",
    "危機範囲は基準範囲の外側でなければなりません",
    "この測定値の日付が、記録が保持できる範囲を超えています",
    "測定時刻が患者の生年月日より前です",
    "物質は必須です",
    "物質は制御文字を含まない 200 文字以内でなければなりません",
    "コード体系は URI（http、https、urn）でなければなりません",
    "コードは 1 〜 64 文字でなければなりません",
    "反応は 500 文字以内でなければなりません",
    "発症は YYYY、YYYY-MM、YYYY-MM-DD のいずれかでなければなりません",
    "代理人には代理条件（根拠、範囲、有効期限）が必要です",
    "代理条件は代理関係にのみ属します",
    "対象はその人のトークンの sub でなければなりません（1 〜 200 文字）",
    "期間: 開始が終了より後です",
    "代理人は自分自身の権限を記録できません",
    "範囲が少なくとも 1 つ必要です",
    "有効期限は記録した時刻より後でなければなりません",
    "有効期限が許される最長期間より先です",
    "記録される前に取り消すことはできません",
    "写真が空です",
    "観察には、単位付きの値も理由もありません",
    "checkpoint_id と checkpoint_digest は一緒に指定します",
    "format は csv または ndjson でなければなりません",
    "メッセージを空にすることはできません",
    "手動の照合には紹介を指定する必要があります",
    "却下では紹介を指定しません",
    "how は matched または dismissed でなければなりません",
    "すでに確認済みです",
    "すでに解決済みです",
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
    "성을 가진 이름이 하나 이상 필요합니다",
    "국가 건강 번호가 자리 표시자(한 자리 숫자 열 개)이며 발급된 번호가 아닙니다",
    "국가 건강 번호가 모듈러스 11 검사를 통과하지 못합니다",
    "식별자에는 시스템과 값이 필요합니다",
    "값도, 값이 없는 이유도 없습니다",
    "값과 값이 없는 이유를 함께 줄 수 없습니다",
    "값이 유한한 수가 아닙니다",
    "값에는 단위가 필요합니다",
    "위험 범위는 기준 범위 밖에 있어야 합니다",
    "이 측정값의 날짜가 기록이 담을 수 있는 범위를 벗어났습니다",
    "측정 시각이 환자의 생년월일보다 앞입니다",
    "물질은 필수입니다",
    "물질은 제어 문자 없이 200자 이내여야 합니다",
    "코드 체계는 URI(http, https 또는 urn)여야 합니다",
    "코드는 1자에서 64자여야 합니다",
    "반응은 500자 이내여야 합니다",
    "발병은 YYYY, YYYY-MM 또는 YYYY-MM-DD여야 합니다",
    "대리인에게는 대리 조건(근거, 범위, 만료)이 필요합니다",
    "대리 조건은 대리 관계에만 속합니다",
    "대상은 그 사람 토큰의 sub여야 합니다(1자에서 200자)",
    "기간: 시작이 종료보다 늦습니다",
    "대리인은 자신의 권한을 직접 기록할 수 없습니다",
    "범위가 하나 이상 필요합니다",
    "만료는 기록한 시각보다 뒤여야 합니다",
    "만료가 허용된 가장 긴 기간보다 멉니다",
    "기록되기 전에는 철회할 수 없습니다",
    "사진이 비어 있습니다",
    "관찰에 단위가 있는 값도 이유도 없습니다",
    "checkpoint_id와 checkpoint_digest는 함께 가야 합니다",
    "format은 csv 또는 ndjson이어야 합니다",
    "메시지는 비어 있으면 안 됩니다",
    "수동 매칭에는 의뢰를 지정해야 합니다",
    "기각에는 의뢰를 지정하지 않습니다",
    "how는 matched 또는 dismissed여야 합니다",
    "이미 검토됨",
    "이미 해결됨",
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
    "inahitajika angalau jina moja lenye jina la ukoo",
    "nambari ya kitaifa ya afya ni kishikilia nafasi (nakala kumi za tarakimu moja), si nambari iliyotolewa",
    "nambari ya kitaifa ya afya imeshindwa ukaguzi wa modulasi 11",
    "kitambulisho kinahitaji mfumo na thamani",
    "hakuna thamani wala sababu ya kutokuwepo kwake",
    "thamani na sababu ya kutokuwa nayo haviwezi kutolewa pamoja",
    "thamani si nambari yenye kikomo",
    "thamani inahitaji kipimo",
    "masafa ya hatari lazima yawe nje ya masafa ya rejea",
    "tarehe katika usomaji huu iko nje ya masafa ambayo rekodi inaweza kushikilia",
    "wakati wa kipimo ni kabla ya tarehe ya kuzaliwa ya mgonjwa",
    "dutu inahitajika",
    "dutu lazima iwe hadi herufi 200, bila herufi za udhibiti",
    "mfumo wa msimbo lazima uwe URI (http, https au urn)",
    "msimbo lazima uwe na herufi 1 hadi 64",
    "athari lazima iwe hadi herufi 500",
    "mwanzo lazima uwe YYYY, YYYY-MM au YYYY-MM-DD",
    "mwakilishi anahitaji masharti ya uwakilishi: msingi, wigo na mwisho wa muda",
    "masharti ya uwakilishi yanahusu uhusiano wa uwakilishi pekee",
    "mhusika lazima awe sub ya tokeni ya mtu huyo (herufi 1 hadi 200)",
    "kipindi: mwanzo uko baada ya mwisho",
    "mwakilishi hawezi kurekodi mamlaka yake mwenyewe",
    "inahitajika angalau wigo mmoja",
    "mwisho wa muda lazima uwe baada ya wakati unaorekodiwa",
    "mwisho wa muda uko mbali kuliko muda mrefu zaidi unaoruhusiwa",
    "haiwezi kubatilishwa kabla ya kurekodiwa",
    "picha ni tupu",
    "uchunguzi hauna thamani yenye kipimo wala sababu",
    "checkpoint_id na checkpoint_digest huenda pamoja",
    "format lazima iwe csv au ndjson",
    "ujumbe haupaswi kuwa mtupu",
    "ulinganisho wa mkono unataja rufaa",
    "kukataa hakutaji rufaa yoyote",
    "how lazima iwe matched au dismissed",
    "imekaguliwa tayari",
    "imetatuliwa tayari",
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
    "minst ett namn med efternamn krävs",
    "det nationella hälsonumret är en platshållare (tio kopior av en siffra), inte ett utfärdat nummer",
    "det nationella hälsonumret klarar inte modulus 11-kontrollen",
    "en identifierare behöver ett system och ett värde",
    "det finns varken värde eller orsak till att det saknas",
    "ett värde och en orsak till att det saknas kan inte anges båda två",
    "värdet är inte ett ändligt tal",
    "ett värde behöver en enhet",
    "det kritiska intervallet måste ligga utanför referensintervallet",
    "ett datum i denna mätning ligger utanför det intervall som journalen kan hålla",
    "mättiden är före patientens födelsedatum",
    "substansen krävs",
    "substansen får vara högst 200 tecken, utan styrtecken",
    "kodsystemet måste vara en URI (http, https eller urn)",
    "koden måste vara 1 till 64 tecken",
    "reaktionen får vara högst 500 tecken",
    "debuten måste vara YYYY, YYYY-MM eller YYYY-MM-DD",
    "ett ombud behöver ombudsvillkor: grund, omfång och giltighetstid",
    "ombudsvillkor hör bara till en ombudsrelation",
    "subjektet måste vara personens token-sub (1 till 200 tecken)",
    "period: början ligger efter slutet",
    "ett ombud kan inte registrera sin egen behörighet",
    "minst ett omfång krävs",
    "giltighetstiden måste sluta efter att den registrerats",
    "giltighetstiden går längre än den längsta tillåtna tiden",
    "den kan inte återkallas innan den registrerades",
    "fotot är tomt",
    "en observation har varken ett värde med enhet eller en orsak",
    "checkpoint_id och checkpoint_digest hör ihop",
    "format måste vara csv eller ndjson",
    "meddelandet får inte vara tomt",
    "en manuell matchning anger remissen",
    "ett avfärdande anger ingen remiss",
    "how måste vara matched eller dismissed",
    "redan granskad",
    "redan löst",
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
    "er is minstens één naam met een achternaam nodig",
    "het nationale gezondheidsnummer is een plaatsaanduiding (tien keer hetzelfde cijfer), geen uitgegeven nummer",
    "het nationale gezondheidsnummer haalt de modulus 11-controle niet",
    "een identificatie heeft een systeem en een waarde nodig",
    "er is geen waarde en geen reden waarom die ontbreekt",
    "een waarde en een reden om er geen te hebben kunnen niet samen worden opgegeven",
    "de waarde is geen eindig getal",
    "een waarde heeft een eenheid nodig",
    "het kritieke bereik moet buiten het referentiebereik liggen",
    "een datum in deze meting valt buiten het bereik dat het dossier kan bevatten",
    "het meetmoment ligt vóór de geboortedatum van de patiënt",
    "de stof is verplicht",
    "de stof mag hoogstens 200 tekens bevatten, zonder stuurtekens",
    "het codesysteem moet een URI zijn (http, https of urn)",
    "de code moet 1 tot 64 tekens bevatten",
    "de reactie mag hoogstens 500 tekens bevatten",
    "het begin moet YYYY, YYYY-MM of YYYY-MM-DD zijn",
    "een vertegenwoordiger heeft voorwaarden nodig: grondslag, reikwijdte en einddatum",
    "voorwaarden voor vertegenwoordiging horen alleen bij een vertegenwoordigingsrelatie",
    "het onderwerp moet de sub van het token van de persoon zijn (1 tot 200 tekens)",
    "periode: het begin ligt na het einde",
    "een vertegenwoordiger kan zijn eigen bevoegdheid niet vastleggen",
    "minstens één reikwijdte is nodig",
    "de einddatum moet na het moment van vastleggen liggen",
    "de einddatum ligt verder weg dan de langste toegestane termijn",
    "het kan niet worden ingetrokken voordat het is vastgelegd",
    "de foto is leeg",
    "een waarneming heeft geen waarde met eenheid en ook geen reden",
    "checkpoint_id en checkpoint_digest horen bij elkaar",
    "format moet csv of ndjson zijn",
    "het bericht mag niet leeg zijn",
    "een handmatige koppeling noemt de verwijzing",
    "een afwijzing noemt geen verwijzing",
    "how moet matched of dismissed zijn",
    "al beoordeeld",
    "al opgelost",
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
    "cần ít nhất một tên có họ",
    "số y tế quốc gia là giá trị giữ chỗ (mười bản sao của một chữ số), không phải số đã cấp",
    "số y tế quốc gia không qua được phép kiểm tra modulo 11",
    "mã định danh cần có hệ thống và giá trị",
    "không có giá trị và cũng không có lý do vắng giá trị",
    "không thể đưa ra cùng lúc một giá trị và lý do không có giá trị",
    "giá trị không phải là số hữu hạn",
    "giá trị cần có đơn vị",
    "khoảng nguy kịch phải nằm ngoài khoảng tham chiếu",
    "có ngày trong kết quả đo này nằm ngoài khoảng mà hồ sơ có thể lưu",
    "thời điểm đo trước ngày sinh của bệnh nhân",
    "chất là bắt buộc",
    "chất chỉ được tối đa 200 ký tự, không có ký tự điều khiển",
    "hệ thống mã phải là URI (http, https hoặc urn)",
    "mã phải có từ 1 đến 64 ký tự",
    "phản ứng chỉ được tối đa 500 ký tự",
    "thời điểm khởi phát phải là YYYY, YYYY-MM hoặc YYYY-MM-DD",
    "người đại diện cần có điều khoản đại diện: căn cứ, phạm vi và thời hạn",
    "điều khoản đại diện chỉ thuộc về một quan hệ đại diện",
    "đối tượng phải là sub của token của người đó (từ 1 đến 200 ký tự)",
    "khoảng thời gian: ngày bắt đầu sau ngày kết thúc",
    "người đại diện không thể tự ghi nhận thẩm quyền của mình",
    "cần ít nhất một phạm vi",
    "thời hạn phải sau thời điểm ghi nhận",
    "thời hạn xa hơn thời hạn dài nhất được phép",
    "không thể thu hồi trước khi được ghi nhận",
    "ảnh trống",
    "một quan sát không có giá trị kèm đơn vị cũng không có lý do",
    "checkpoint_id và checkpoint_digest đi cùng nhau",
    "format phải là csv hoặc ndjson",
    "tin nhắn không được để trống",
    "khớp thủ công phải nêu giấy giới thiệu",
    "bác bỏ không nêu giấy giới thiệu nào",
    "how phải là matched hoặc dismissed",
    "đã được xem xét",
    "đã được giải quyết",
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
    "mindestens ein Name mit Familienname ist erforderlich",
    "die nationale Gesundheitsnummer ist ein Platzhalter (zehn Kopien einer Ziffer), keine ausgegebene Nummer",
    "die nationale Gesundheitsnummer besteht die Modulus-11-Prüfung nicht",
    "ein Identifikator braucht ein System und einen Wert",
    "es gibt weder einen Wert noch einen Grund für sein Fehlen",
    "ein Wert und ein Grund für dessen Fehlen können nicht beide angegeben werden",
    "der Wert ist keine endliche Zahl",
    "ein Wert braucht eine Einheit",
    "der kritische Bereich muss außerhalb des Referenzbereichs liegen",
    "ein Datum in dieser Messung liegt außerhalb des Bereichs, den die Akte aufnehmen kann",
    "der Messzeitpunkt liegt vor dem Geburtsdatum des Patienten",
    "die Substanz ist erforderlich",
    "die Substanz darf höchstens 200 Zeichen lang sein, ohne Steuerzeichen",
    "das Codesystem muss ein URI sein (http, https oder urn)",
    "der Code muss 1 bis 64 Zeichen lang sein",
    "die Reaktion darf höchstens 500 Zeichen lang sein",
    "der Beginn muss YYYY, YYYY-MM oder YYYY-MM-DD sein",
    "ein Vertreter braucht Vertretungsbedingungen: Grundlage, Umfang und Ablauf",
    "Vertretungsbedingungen gehören nur zu einer Vertretungsbeziehung",
    "das Subjekt muss das sub des Tokens der Person sein (1 bis 200 Zeichen)",
    "Zeitraum: der Beginn liegt nach dem Ende",
    "ein Vertreter kann seine eigene Befugnis nicht erfassen",
    "mindestens ein Umfang ist erforderlich",
    "der Ablauf muss nach dem Zeitpunkt der Erfassung liegen",
    "der Ablauf liegt weiter entfernt als die längste zulässige Frist",
    "sie kann nicht widerrufen werden, bevor sie erfasst wurde",
    "das Foto ist leer",
    "eine Beobachtung hat weder einen Wert mit Einheit noch einen Grund",
    "checkpoint_id und checkpoint_digest gehören zusammen",
    "format muss csv oder ndjson sein",
    "die Nachricht darf nicht leer sein",
    "eine manuelle Zuordnung nennt die Überweisung",
    "eine Ablehnung nennt keine Überweisung",
    "how muss matched oder dismissed sein",
    "bereits geprüft",
    "bereits gelöst",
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
    "é necessário pelo menos um nome com sobrenome",
    "o número nacional de saúde é um marcador (dez cópias de um dígito), não um número emitido",
    "o número nacional de saúde não passa na verificação do módulo 11",
    "um identificador precisa de um sistema e de um valor",
    "não há valor nem motivo para a ausência",
    "um valor e um motivo para não ter valor não podem ser dados juntos",
    "o valor não é um número finito",
    "um valor precisa de uma unidade",
    "a faixa crítica deve ficar fora da faixa de referência",
    "uma data desta leitura está fora da faixa que o registro pode conter",
    "o momento da medição é anterior à data de nascimento do paciente",
    "a substância é obrigatória",
    "a substância deve ter até 200 caracteres, sem caracteres de controle",
    "o sistema de códigos deve ser um URI (http, https ou urn)",
    "o código deve ter de 1 a 64 caracteres",
    "a reação deve ter até 500 caracteres",
    "o início deve ser YYYY, YYYY-MM ou YYYY-MM-DD",
    "um representante precisa de condições de representação: base, âmbitos e validade",
    "as condições de representação pertencem apenas a uma relação de representação",
    "o sujeito deve ser o sub do token da pessoa (de 1 a 200 caracteres)",
    "período: o início é posterior ao fim",
    "um representante não pode registrar a própria autoridade",
    "é necessário pelo menos um âmbito",
    "a validade deve ser posterior ao momento em que é registrada",
    "a validade fica mais longe do que o prazo máximo permitido",
    "não pode ser revogado antes de ter sido registrado",
    "a foto está vazia",
    "uma observação não tem valor com unidade nem motivo",
    "checkpoint_id e checkpoint_digest andam juntos",
    "format deve ser csv ou ndjson",
    "a mensagem não pode estar em branco",
    "uma correspondência manual nomeia o encaminhamento",
    "uma dispensa não nomeia nenhum encaminhamento",
    "how deve ser matched ou dismissed",
    "já revisado",
    "já resolvido",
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
    "é necessário pelo menos um nome com apelido",
    "o número nacional de saúde é um marcador (dez cópias de um algarismo), não um número emitido",
    "o número nacional de saúde não passa na verificação do módulo 11",
    "um identificador precisa de um sistema e de um valor",
    "não há valor nem motivo para a ausência",
    "um valor e um motivo para não ter valor não podem ser dados em simultâneo",
    "o valor não é um número finito",
    "um valor precisa de uma unidade",
    "o intervalo crítico deve ficar fora do intervalo de referência",
    "uma data desta leitura está fora do intervalo que o registo pode conter",
    "o momento da medição é anterior à data de nascimento do utente",
    "a substância é obrigatória",
    "a substância deve ter até 200 carateres, sem carateres de controlo",
    "o sistema de códigos deve ser um URI (http, https ou urn)",
    "o código deve ter de 1 a 64 carateres",
    "a reação deve ter até 500 carateres",
    "o início deve ser YYYY, YYYY-MM ou YYYY-MM-DD",
    "um representante precisa de condições de representação: base, âmbitos e validade",
    "as condições de representação pertencem apenas a uma relação de representação",
    "o sujeito deve ser o sub do token da pessoa (de 1 a 200 carateres)",
    "período: o início é posterior ao fim",
    "um representante não pode registar a própria autoridade",
    "é necessário pelo menos um âmbito",
    "a validade deve ser posterior ao momento em que é registada",
    "a validade fica mais longe do que o prazo máximo permitido",
    "não pode ser revogado antes de ter sido registado",
    "a fotografia está vazia",
    "uma observação não tem valor com unidade nem motivo",
    "checkpoint_id e checkpoint_digest andam juntos",
    "format deve ser csv ou ndjson",
    "a mensagem não pode estar em branco",
    "uma correspondência manual nomeia o encaminhamento",
    "uma dispensa não nomeia nenhum encaminhamento",
    "how deve ser matched ou dismissed",
    "já revisto",
    "já resolvido",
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
    "خاندانی نام والا کم از کم ایک نام درکار ہے",
    "قومی صحت نمبر ایک عارضی نشان ہے (ایک ہندسے کی دس نقلیں)، جاری کردہ نمبر نہیں",
    "قومی صحت نمبر ماڈیولس 11 کی جانچ میں ناکام ہے",
    "شناخت کنندہ کو نظام اور قدر درکار ہے",
    "نہ کوئی قدر ہے اور نہ قدر نہ ہونے کی وجہ",
    "قدر اور قدر نہ ہونے کی وجہ دونوں ایک ساتھ نہیں دی جا سکتیں",
    "یہ قدر محدود عدد نہیں ہے",
    "قدر کو اکائی درکار ہے",
    "نازک حد حوالہ حد سے باہر ہونی چاہیے",
    "اس پیمائش کی کوئی تاریخ اس حد سے باہر ہے جو ریکارڈ سنبھال سکتا ہے",
    "پیمائش کا وقت مریض کی تاریخِ پیدائش سے پہلے ہے",
    "مادہ درکار ہے",
    "مادہ زیادہ سے زیادہ 200 حروف کا ہونا چاہیے، کنٹرول حروف کے بغیر",
    "کوڈ نظام URI ہونا چاہیے (http، https یا urn)",
    "کوڈ 1 سے 64 حروف کا ہونا چاہیے",
    "ردِعمل زیادہ سے زیادہ 500 حروف کا ہونا چاہیے",
    "آغاز YYYY، YYYY-MM یا YYYY-MM-DD ہونا چاہیے",
    "نمائندے کو نمائندگی کی شرائط درکار ہیں: بنیاد، دائرے اور میعاد",
    "نمائندگی کی شرائط صرف نمائندگی کے تعلق سے متعلق ہیں",
    "موضوع شخص کے ٹوکن کا sub ہونا چاہیے (1 سے 200 حروف)",
    "مدت: آغاز اختتام کے بعد ہے",
    "نمائندہ اپنا اختیار خود درج نہیں کر سکتا",
    "کم از کم ایک دائرہ درکار ہے",
    "میعاد اس وقت کے بعد کی ہونی چاہیے جب اسے درج کیا گیا",
    "میعاد اجازت یافتہ سب سے طویل مدت سے بھی آگے ہے",
    "اسے درج کیے جانے سے پہلے منسوخ نہیں کیا جا سکتا",
    "تصویر خالی ہے",
    "کسی مشاہدے میں نہ اکائی والی قدر ہے اور نہ وجہ",
    "checkpoint_id اور checkpoint_digest ساتھ ساتھ آتے ہیں",
    "format csv یا ndjson ہونا چاہیے",
    "پیغام خالی نہیں ہونا چاہیے",
    "ہاتھ سے ملاپ میں حوالے کا نام ہونا چاہیے",
    "مسترد کرنے میں کسی حوالے کا نام نہیں ہوتا",
    "how matched یا dismissed ہونا چاہیے",
    "پہلے ہی جائزہ لیا جا چکا ہے",
    "پہلے ہی حل ہو چکا ہے",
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
    "mindst ét navn med efternavn er påkrævet",
    "det nationale sundhedsnummer er en pladsholder (ti kopier af ét ciffer), ikke et udstedt nummer",
    "det nationale sundhedsnummer består ikke modulus 11-kontrollen",
    "en identifikator har brug for et system og en værdi",
    "der er hverken en værdi eller en grund til, at den mangler",
    "en værdi og en grund til ingen værdi kan ikke angives sammen",
    "værdien er ikke et endeligt tal",
    "en værdi har brug for en enhed",
    "det kritiske interval skal ligge uden for referenceintervallet",
    "en dato i denne måling ligger uden for det interval, journalen kan rumme",
    "måletidspunktet ligger før patientens fødselsdato",
    "stoffet er påkrævet",
    "stoffet må højst være 200 tegn uden kontroltegn",
    "kodesystemet skal være en URI (http, https eller urn)",
    "koden skal være på 1 til 64 tegn",
    "reaktionen må højst være 500 tegn",
    "debut skal være YYYY, YYYY-MM eller YYYY-MM-DD",
    "en stedfortræder har brug for vilkår: grundlag, omfang og udløb",
    "vilkår for stedfortræderskab hører kun til et stedfortræderforhold",
    "emnet skal være sub i personens token (1 til 200 tegn)",
    "periode: starten ligger efter slutningen",
    "en stedfortræder kan ikke registrere sin egen myndighed",
    "mindst ét omfang er påkrævet",
    "udløbet skal ligge efter det tidspunkt, det registreres",
    "udløbet ligger længere væk end den længste tilladte frist",
    "det kan ikke tilbagekaldes, før det er registreret",
    "fotoet er tomt",
    "en observation har hverken en værdi med enhed eller en grund",
    "checkpoint_id og checkpoint_digest hører sammen",
    "format skal være csv eller ndjson",
    "beskeden må ikke være tom",
    "en manuel match nævner henvisningen",
    "en afvisning nævner ingen henvisning",
    "how skal være matched eller dismissed",
    "allerede gennemgået",
    "allerede løst",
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
    "è richiesto almeno un nome con cognome",
    "il numero sanitario nazionale è un segnaposto (dieci copie di una cifra), non un numero emesso",
    "il numero sanitario nazionale non supera il controllo modulo 11",
    "un identificatore richiede un sistema e un valore",
    "non c'è né un valore né un motivo della sua assenza",
    "un valore e un motivo per non averlo non possono essere indicati insieme",
    "il valore non è un numero finito",
    "un valore richiede un'unità",
    "l'intervallo critico deve cadere fuori dall'intervallo di riferimento",
    "una data di questa misurazione è fuori dall'intervallo che la cartella può contenere",
    "l'ora della misurazione è precedente alla data di nascita del paziente",
    "la sostanza è obbligatoria",
    "la sostanza deve avere al massimo 200 caratteri, senza caratteri di controllo",
    "il sistema di codifica deve essere un URI (http, https o urn)",
    "il codice deve avere da 1 a 64 caratteri",
    "la reazione deve avere al massimo 500 caratteri",
    "l'esordio deve essere YYYY, YYYY-MM o YYYY-MM-DD",
    "un delegato richiede condizioni di delega: base, ambiti e scadenza",
    "le condizioni di delega appartengono solo a una relazione di delega",
    "il soggetto deve essere il sub del token della persona (da 1 a 200 caratteri)",
    "periodo: l'inizio è successivo alla fine",
    "un delegato non può registrare la propria autorità",
    "è richiesto almeno un ambito",
    "la scadenza deve essere successiva al momento della registrazione",
    "la scadenza è più lontana del termine massimo consentito",
    "non può essere revocato prima di essere stato registrato",
    "la foto è vuota",
    "un'osservazione non ha né un valore con unità né un motivo",
    "checkpoint_id e checkpoint_digest vanno insieme",
    "format deve essere csv o ndjson",
    "il messaggio non deve essere vuoto",
    "una corrispondenza manuale indica l'invio",
    "uno scarto non indica alcun invio",
    "how deve essere matched o dismissed",
    "già esaminato",
    "già risolto",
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
    if usize::try_from(body.size_hint().lower()).is_ok_and(|n| n > MAX_BODY) {
        return Response::from_parts(parts, body);
    }
    let mut data = body.into_data_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = data.next().await {
        let chunk = match chunk {
            Ok(chunk) => chunk,
            Err(err) => {
                let failed = stream::iter([Err::<Bytes, _>(err)]);
                return Response::from_parts(parts, Body::from_stream(failed));
            }
        };
        if bytes
            .len()
            .checked_add(chunk.len())
            .is_none_or(|n| n > MAX_BODY)
        {
            // Replay everything already read, including the frame crossing the limit.
            let prefix = stream::iter([Ok(Bytes::from(bytes)), Ok(chunk)]);
            return Response::from_parts(parts, Body::from_stream(prefix.chain(data)));
        }
        bytes.extend_from_slice(&chunk);
    }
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
    use axum::{Router, body::to_bytes, http::StatusCode, routing::get};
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
                    "checkpoint_digest",
                    "YYYY-MM-DD",
                    "ndjson",
                    "URI",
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
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut dirs = vec![
            root.join("src"),
            root.join("electronic-patient-record-domain").join("src"),
        ];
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

    #[tokio::test]
    async fn translation_limit_preserves_large_problems_with_or_without_a_length() {
        for size in [MAX_BODY - 1, MAX_BODY, MAX_BODY + 1, MAX_BODY + 100] {
            let mut original = br#"{"detail":"forbidden","code":"keep","status":403}"#.to_vec();
            original.resize(size, b' ');
            for known in [true, false] {
                for lang in ["en", "fr-CA"] {
                    let bytes = Bytes::copy_from_slice(&original);
                    let app = Router::new()
                        .route(
                            "/",
                            get(move || async move {
                                let body = if known {
                                    Body::from(bytes)
                                } else {
                                    let chunks = bytes
                                        .chunks(4097)
                                        .map(|part| {
                                            Ok::<_, std::io::Error>(Bytes::copy_from_slice(part))
                                        })
                                        .collect::<Vec<_>>();
                                    Body::from_stream(stream::iter(chunks))
                                };
                                (
                                    StatusCode::FORBIDDEN,
                                    [(header::CONTENT_TYPE, "application/problem+json")],
                                    body,
                                )
                            }),
                        )
                        .layer(axum::middleware::from_fn(translate_mw));
                    let response = app
                        .oneshot(
                            Request::builder()
                                .uri("/")
                                .header(header::ACCEPT_LANGUAGE, lang)
                                .body(Body::empty())
                                .unwrap(),
                        )
                        .await
                        .unwrap();
                    assert_eq!(response.status(), StatusCode::FORBIDDEN);
                    let bytes = to_bytes(response.into_body(), MAX_BODY + 1024)
                        .await
                        .unwrap();
                    if size > MAX_BODY {
                        assert_eq!(bytes.len(), size);
                        assert_eq!(bytes, original);
                    }
                    let value: Value = serde_json::from_slice(&bytes).unwrap();
                    assert_eq!(value["code"], "keep");
                    assert_eq!(
                        value["detail"],
                        if size <= MAX_BODY && lang == "fr-CA" {
                            "interdit"
                        } else {
                            "forbidden"
                        }
                    );
                }
            }
        }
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
