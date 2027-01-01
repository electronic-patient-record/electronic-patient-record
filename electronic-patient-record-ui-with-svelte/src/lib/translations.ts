// Translations of the access-log filter form on `/my-record` (SE-6).
//
// MACHINE-WRITTEN. No speaker of any language here has reviewed these, and nothing may call them
// reviewed until one has (AGENTS.md). Welsh (`cy-001`) has a full table of the UI's words
// (`strings.cy.ts`, see `i18n.ts`); for the other locales the rest of the UI is English. A locale
// with no entry here falls back to English through `logFormStrings`.
import { STRINGS } from "./strings.js";
import { baseLocale, type Locale } from "./locales.js";
import type { Strings } from "./i18n.js";
import { CY } from "./strings.cy.js";

export const LOG_FORM_KEYS = [
  "filterTitle",
  "zone",
  "from",
  "to",
  "by",
  "byAny",
  "byYou",
  "byStaff",
  "outcome",
  "outcomeAny",
  "refusedOnly",
  "okOnly",
  "purposeFilter",
  "purposeAny",
  "apply",
  "clear",
  "download",
  "downloadCut",
  "badDay",
] as const;

export type LogFormStrings = Record<(typeof LOG_FORM_KEYS)[number], string> & {
  purposes: Record<keyof typeof STRINGS.accessLogPurposes, string>;
};

/** The form's words from a full table of the UI's words (`STRINGS`, or a locale's own). */
function fromTable(t: Strings): LogFormStrings {
  return {
    filterTitle: t.accessLogFilterTitle,
    zone: t.accessLogZone,
    from: t.accessLogFrom,
    to: t.accessLogTo,
    by: t.accessLogBy,
    byAny: t.accessLogByAny,
    byYou: t.accessLogByYou,
    byStaff: t.accessLogByStaff,
    outcome: t.accessLogOutcome,
    outcomeAny: t.accessLogOutcomeAny,
    refusedOnly: t.accessLogRefusedOnly,
    okOnly: t.accessLogOkOnly,
    purposeFilter: t.accessLogPurposeFilter,
    purposeAny: t.accessLogPurposeAny,
    apply: t.accessLogApply,
    clear: t.accessLogClear,
    download: t.accessLogDownload,
    downloadCut: t.accessLogDownloadCut,
    badDay: t.accessLogBadDay,
    purposes: t.accessLogPurposes,
  };
}

/** English, from the one table the rest of the UI reads. */
const en: LogFormStrings = fromTable(STRINGS);

const de: LogFormStrings = {
  filterTitle: "Protokoll eingrenzen",
  zone: "Tage und Uhrzeiten hier gelten in Ihrer Zeitzone: {zone}.",
  from: "Von (Tag)",
  to: "Bis einschließlich (Tag)",
  by: "Wer",
  byAny: "Jeder",
  byYou: "Nur ich",
  byStaff: "Nur andere",
  outcome: "Ergebnis",
  outcomeAny: "Alle",
  refusedOnly: "Nur abgelehnte Zugriffsversuche",
  okOnly: "Nur erfolgreiche",
  purposeFilter: "Zweck",
  purposeAny: "Beliebiger Zweck",
  apply: "Anwenden",
  clear: "Zurücksetzen",
  download: "Als CSV-Datei herunterladen (bis zu 1000 neueste Einträge)",
  downloadCut:
    "Die Datei enthält nur die 1000 neuesten Einträge. Grenzen Sie die Tage ein, um ältere zu erhalten.",
  badDay: "Bitte echte Tage im Format 2026-10-21 angeben.",
  purposes: {
    treatment: "Behandlung",
    emergency: "Notfall",
    operations: "Betrieb des Dienstes",
    payment: "Abrechnung",
    research: "Forschung",
    "patient-access": "Sie oder Ihr Vertreter beim Ansehen der Akte",
    audit: "Prüfung des Zugriffsprotokolls",
  },
};

const es: LogFormStrings = {
  filterTitle: "Filtrar el registro",
  zone: "Los días y las horas aquí están en su zona horaria: {zone}.",
  from: "Desde (día)",
  to: "Hasta e incluyendo (día)",
  by: "Quién",
  byAny: "Cualquiera",
  byYou: "Solo yo",
  byStaff: "Solo otras personas",
  outcome: "Resultado",
  outcomeAny: "Todos",
  refusedOnly: "Solo intentos rechazados",
  okOnly: "Solo los que se lograron",
  purposeFilter: "Finalidad",
  purposeAny: "Cualquier finalidad",
  apply: "Aplicar",
  clear: "Borrar",
  download:
    "Descargar como archivo CSV (hasta las 1000 entradas más recientes)",
  downloadCut:
    "El archivo solo contiene las 1000 entradas más recientes. Acote los días para obtener las anteriores.",
  badDay: "Use días reales escritos como 2026-10-21.",
  purposes: {
    treatment: "Tratamiento",
    emergency: "Emergencia",
    operations: "Funcionamiento del servicio",
    payment: "Pago",
    research: "Investigación",
    "patient-access": "Usted o su representante viendo el historial",
    audit: "Revisión del registro de auditoría",
  },
};

const fr: LogFormStrings = {
  filterTitle: "Filtrer le journal",
  zone: "Les jours et les heures sont ici dans votre fuseau horaire : {zone}.",
  from: "Du (jour)",
  to: "Jusqu'au (jour) inclus",
  by: "Qui",
  byAny: "N'importe qui",
  byYou: "Moi seulement",
  byStaff: "Les autres seulement",
  outcome: "Résultat",
  outcomeAny: "Tous",
  refusedOnly: "Tentatives refusées seulement",
  okOnly: "Accès réussis seulement",
  purposeFilter: "Finalité",
  purposeAny: "Toute finalité",
  apply: "Appliquer",
  clear: "Effacer",
  download:
    "Télécharger en fichier CSV (jusqu'à 1000 entrées les plus récentes)",
  downloadCut:
    "Le fichier ne contient que les 1000 entrées les plus récentes. Réduisez les jours pour obtenir les plus anciennes.",
  badDay: "Saisissez de vrais jours écrits comme 2026-10-21.",
  purposes: {
    treatment: "Soins",
    emergency: "Urgence",
    operations: "Fonctionnement du service",
    payment: "Paiement",
    research: "Recherche",
    "patient-access": "Vous ou votre mandataire consultant le dossier",
    audit: "Revue de la piste d'audit",
  },
};

const ru: LogFormStrings = {
  filterTitle: "Сузить журнал",
  zone: "Дни и время здесь указаны в вашем часовом поясе: {zone}.",
  from: "С (день)",
  to: "По (день включительно)",
  by: "Кто",
  byAny: "Кто угодно",
  byYou: "Только я",
  byStaff: "Только другие",
  outcome: "Итог",
  outcomeAny: "Все",
  refusedOnly: "Только отклонённые попытки",
  okOnly: "Только успешные",
  purposeFilter: "Цель",
  purposeAny: "Любая цель",
  apply: "Применить",
  clear: "Сбросить",
  download: "Скачать как файл CSV (до 1000 последних записей)",
  downloadCut:
    "В файле только 1000 последних записей. Сузьте дни, чтобы получить более старые.",
  badDay: "Используйте настоящие дни в виде 2026-10-21.",
  purposes: {
    treatment: "Лечение",
    emergency: "Экстренная ситуация",
    operations: "Работа службы",
    payment: "Оплата",
    research: "Исследование",
    "patient-access": "Вы или ваш представитель просматриваете карту",
    audit: "Проверка журнала аудита",
  },
};

const bn: LogFormStrings = {
  filterTitle: "লগ সংকীর্ণ করুন",
  zone: "এখানকার দিন ও সময় আপনার সময় অঞ্চলে: {zone}।",
  from: "থেকে (দিন)",
  to: "পর্যন্ত, এই দিনসহ (দিন)",
  by: "কে",
  byAny: "যে কেউ",
  byYou: "শুধু আমি",
  byStaff: "শুধু অন্যরা",
  outcome: "ফল",
  outcomeAny: "সব",
  refusedOnly: "শুধু প্রত্যাখ্যাত চেষ্টা",
  okOnly: "শুধু সফল",
  purposeFilter: "উদ্দেশ্য",
  purposeAny: "যেকোনো উদ্দেশ্য",
  apply: "প্রয়োগ করুন",
  clear: "মুছে ফেলুন",
  download: "CSV ফাইল হিসেবে নামান (সর্বশেষ 1000টি এন্ট্রি পর্যন্ত)",
  downloadCut:
    "ফাইলে শুধু সর্বশেষ 1000টি এন্ট্রি আছে। পুরনোগুলি পেতে দিনগুলি সংকীর্ণ করুন।",
  badDay: "2026-10-21-এর মতো লেখা প্রকৃত দিন ব্যবহার করুন।",
  purposes: {
    treatment: "চিকিৎসা",
    emergency: "জরুরি অবস্থা",
    operations: "সেবা পরিচালনা",
    payment: "অর্থ প্রদান",
    research: "গবেষণা",
    "patient-access": "আপনি বা আপনার প্রতিনিধি নথি দেখছেন",
    audit: "নিরীক্ষা পথ পর্যালোচনা",
  },
};

const id: LogFormStrings = {
  filterTitle: "Persempit log",
  zone: "Hari dan waktu di sini menurut zona waktu Anda: {zone}.",
  from: "Dari (hari)",
  to: "Sampai dengan (hari)",
  by: "Siapa",
  byAny: "Siapa saja",
  byYou: "Hanya saya",
  byStaff: "Hanya orang lain",
  outcome: "Hasil",
  outcomeAny: "Semua",
  refusedOnly: "Hanya percobaan yang ditolak",
  okOnly: "Hanya yang berhasil",
  purposeFilter: "Tujuan",
  purposeAny: "Tujuan apa pun",
  apply: "Terapkan",
  clear: "Hapus",
  download: "Unduh sebagai berkas CSV (hingga 1000 entri terbaru)",
  downloadCut:
    "Berkas hanya memuat 1000 entri terbaru. Persempit hari untuk mendapatkan yang lebih lama.",
  badDay: "Gunakan hari yang sebenarnya, ditulis seperti 2026-10-21.",
  purposes: {
    treatment: "Pengobatan",
    emergency: "Darurat",
    operations: "Menjalankan layanan",
    payment: "Pembayaran",
    research: "Penelitian",
    "patient-access": "Anda atau wakil Anda melihat rekam",
    audit: "Meninjau jejak audit",
  },
};

const ja: LogFormStrings = {
  filterTitle: "ログを絞り込む",
  zone: "ここでの日付と時刻は、お使いのタイムゾーン（{zone}）です。",
  from: "開始日",
  to: "終了日（この日を含む）",
  by: "実行者",
  byAny: "誰でも",
  byYou: "自分のみ",
  byStaff: "ほかの人のみ",
  outcome: "結果",
  outcomeAny: "すべて",
  refusedOnly: "拒否された試行のみ",
  okOnly: "成功したもののみ",
  purposeFilter: "目的",
  purposeAny: "すべての目的",
  apply: "適用",
  clear: "クリア",
  download: "CSV ファイルとしてダウンロード（最新の 1000 件まで）",
  downloadCut:
    "ファイルには最新の 1000 件のみが含まれます。古いものを取得するには、日数を絞り込んでください。",
  badDay: "2026-10-21 のように、実在する日付を入力してください。",
  purposes: {
    treatment: "治療",
    emergency: "緊急",
    operations: "サービスの運用",
    payment: "支払い",
    research: "研究",
    "patient-access": "ご本人または代理人による記録の閲覧",
    audit: "監査証跡の確認",
  },
};

const ko: LogFormStrings = {
  filterTitle: "로그 좁히기",
  zone: "여기의 날짜와 시간은 회원님의 시간대({zone})입니다.",
  from: "시작(일)",
  to: "종료(이 날 포함)",
  by: "누가",
  byAny: "누구나",
  byYou: "나만",
  byStaff: "다른 사람만",
  outcome: "결과",
  outcomeAny: "전체",
  refusedOnly: "거부된 시도만",
  okOnly: "성공한 것만",
  purposeFilter: "목적",
  purposeAny: "모든 목적",
  apply: "적용",
  clear: "지우기",
  download: "CSV 파일로 내려받기(최근 1000건까지)",
  downloadCut:
    "파일에는 최근 1000건만 담깁니다. 이전 항목을 받으려면 일수를 좁히십시오.",
  badDay: "2026-10-21처럼 실제로 존재하는 날짜를 입력하십시오.",
  purposes: {
    treatment: "진료",
    emergency: "응급",
    operations: "서비스 운영",
    payment: "지불",
    research: "연구",
    "patient-access": "본인 또는 대리인의 기록 열람",
    audit: "감사 추적 검토",
  },
};

const sw: LogFormStrings = {
  filterTitle: "Punguza kumbukumbu",
  zone: "Siku na saa hapa ziko katika saa za eneo lako: {zone}.",
  from: "Kuanzia (siku)",
  to: "Hadi na ikiwemo (siku)",
  by: "Nani",
  byAny: "Yeyote",
  byYou: "Mimi pekee",
  byStaff: "Wengine pekee",
  outcome: "Matokeo",
  outcomeAny: "Yote",
  refusedOnly: "Majaribio yaliyokataliwa pekee",
  okOnly: "Yaliyofanikiwa pekee",
  purposeFilter: "Madhumuni",
  purposeAny: "Madhumuni yoyote",
  apply: "Tumia",
  clear: "Futa",
  download: "Pakua kama faili ya CSV (hadi vipengele 1000 vya karibuni zaidi)",
  downloadCut:
    "Faili ina vipengele 1000 vya karibuni zaidi pekee. Punguza siku ili kupata vya zamani zaidi.",
  badDay: "Tumia siku halisi zilizoandikwa kama 2026-10-21.",
  purposes: {
    treatment: "Matibabu",
    emergency: "Dharura",
    operations: "Kuendesha huduma",
    payment: "Malipo",
    research: "Utafiti",
    "patient-access": "Wewe au mwakilishi wako mkiangalia rekodi",
    audit: "Kukagua kumbukumbu za ukaguzi",
  },
};

const sv: LogFormStrings = {
  filterTitle: "Avgränsa loggen",
  zone: "Dagar och tider här anges i din tidszon: {zone}.",
  from: "Från (dag)",
  to: "Till och med (dag)",
  by: "Vem",
  byAny: "Vem som helst",
  byYou: "Endast jag",
  byStaff: "Endast andra",
  outcome: "Utfall",
  outcomeAny: "Alla",
  refusedOnly: "Endast nekade försök",
  okOnly: "Endast lyckade",
  purposeFilter: "Ändamål",
  purposeAny: "Valfritt ändamål",
  apply: "Tillämpa",
  clear: "Rensa",
  download: "Ladda ned som en CSV-fil (upp till de 1000 senaste posterna)",
  downloadCut:
    "Filen innehåller endast de 1000 senaste posterna. Avgränsa dagarna för att få äldre.",
  badDay: "Använd verkliga dagar skrivna som 2026-10-21.",
  purposes: {
    treatment: "Behandling",
    emergency: "Nödsituation",
    operations: "Driften av tjänsten",
    payment: "Betalning",
    research: "Forskning",
    "patient-access": "Du eller ditt ombud tittar på journalen",
    audit: "Granskning av spårloggen",
  },
};

const nl: LogFormStrings = {
  filterTitle: "Het logboek beperken",
  zone: "Dagen en tijden hier zijn in uw tijdzone: {zone}.",
  from: "Vanaf (dag)",
  to: "Tot en met (dag)",
  by: "Wie",
  byAny: "Iedereen",
  byYou: "Alleen ik",
  byStaff: "Alleen anderen",
  outcome: "Uitkomst",
  outcomeAny: "Alle",
  refusedOnly: "Alleen geweigerde pogingen",
  okOnly: "Alleen geslaagde",
  purposeFilter: "Doel",
  purposeAny: "Elk doel",
  apply: "Toepassen",
  clear: "Wissen",
  download:
    "Downloaden als CSV-bestand (tot de 1000 meest recente vermeldingen)",
  downloadCut:
    "Het bestand bevat alleen de 1000 meest recente vermeldingen. Beperk de dagen om oudere te krijgen.",
  badDay: "Gebruik echte dagen geschreven als 2026-10-21.",
  purposes: {
    treatment: "Behandeling",
    emergency: "Noodgeval",
    operations: "De dienst draaiend houden",
    payment: "Betaling",
    research: "Onderzoek",
    "patient-access": "U of uw gemachtigde die het dossier bekijkt",
    audit: "Het auditspoor beoordelen",
  },
};

const vi: LogFormStrings = {
  filterTitle: "Thu hẹp nhật ký",
  zone: "Ngày và giờ ở đây theo múi giờ của quý vị: {zone}.",
  from: "Từ (ngày)",
  to: "Đến hết (ngày)",
  by: "Ai",
  byAny: "Bất kỳ ai",
  byYou: "Chỉ tôi",
  byStaff: "Chỉ người khác",
  outcome: "Kết quả",
  outcomeAny: "Tất cả",
  refusedOnly: "Chỉ các lần thử bị từ chối",
  okOnly: "Chỉ các lần thành công",
  purposeFilter: "Mục đích",
  purposeAny: "Bất kỳ mục đích nào",
  apply: "Áp dụng",
  clear: "Xóa bộ lọc",
  download: "Tải xuống dưới dạng tệp CSV (tối đa 1000 mục gần nhất)",
  downloadCut:
    "Tệp chỉ chứa 1000 mục gần nhất. Hãy thu hẹp các ngày để lấy các mục cũ hơn.",
  badDay: "Hãy dùng ngày có thật viết như 2026-10-21.",
  purposes: {
    treatment: "Điều trị",
    emergency: "Khẩn cấp",
    operations: "Vận hành dịch vụ",
    payment: "Thanh toán",
    research: "Nghiên cứu",
    "patient-access": "Quý vị hoặc người được ủy quyền xem hồ sơ",
    audit: "Xem xét nhật ký kiểm toán",
  },
};

const pt: LogFormStrings = {
  filterTitle: "Restringir o registro de acessos",
  zone: "Os dias e horas aqui estão no seu fuso horário: {zone}.",
  from: "De (dia)",
  to: "Até e incluindo (dia)",
  by: "Quem",
  byAny: "Qualquer pessoa",
  byYou: "Só eu",
  byStaff: "Só outros",
  outcome: "Resultado",
  outcomeAny: "Todos",
  refusedOnly: "Só tentativas recusadas",
  okOnly: "Só as bem-sucedidas",
  purposeFilter: "Finalidade",
  purposeAny: "Qualquer finalidade",
  apply: "Aplicar",
  clear: "Limpar",
  download: "Baixar como arquivo CSV (até as 1000 entradas mais recentes)",
  downloadCut:
    "O arquivo contém apenas as 1000 entradas mais recentes. Restrinja os dias para obter as mais antigas.",
  badDay: "Use dias reais escritos como 2026-10-21.",
  purposes: {
    treatment: "Tratamento",
    emergency: "Emergência",
    operations: "Funcionamento do serviço",
    payment: "Pagamento",
    research: "Pesquisa",
    "patient-access": "Você ou o seu procurador consultando o registro",
    audit: "Revisão da trilha de auditoria",
  },
};

const zh: LogFormStrings = {
  filterTitle: "筛选记录",
  zone: "此处的日期和时间使用您的时区:{zone}。",
  from: "从(日期)",
  to: "截至并包括(日期)",
  by: "谁",
  byAny: "任何人",
  byYou: "仅我本人",
  byStaff: "仅其他人",
  outcome: "结果",
  outcomeAny: "全部",
  refusedOnly: "仅被拒绝的尝试",
  okOnly: "仅成功的",
  purposeFilter: "目的",
  purposeAny: "任何目的",
  apply: "应用",
  clear: "清除",
  download: "下载为 CSV 文件(最多最近 1000 条记录)",
  downloadCut: "文件仅包含最近的 1000 条记录。请缩小日期范围以获取更早的记录。",
  badDay: "请输入真实的日期,格式如 2026-10-21。",
  purposes: {
    treatment: "治疗",
    emergency: "紧急情况",
    operations: "服务运营",
    payment: "付款",
    research: "研究",
    "patient-access": "您或您的代理人查看记录",
    audit: "审查审计记录",
  },
};

const zhtw: LogFormStrings = {
  filterTitle: "篩選記錄",
  zone: "此處的日期和時間使用您的時區:{zone}。",
  from: "從(日期)",
  to: "截至幷包括(日期)",
  by: "誰",
  byAny: "任何人",
  byYou: "僅我本人",
  byStaff: "僅其他人",
  outcome: "結果",
  outcomeAny: "全部",
  refusedOnly: "僅被拒絕的嘗試",
  okOnly: "僅成功的",
  purposeFilter: "目的",
  purposeAny: "任何目的",
  apply: "應用",
  clear: "清除",
  download: "下載為 CSV 檔案(最多最近 1000 條記錄)",
  downloadCut: "檔案僅包含最近的 1000 條記錄。請縮小日期範圍以獲取更早的記錄。",
  badDay: "請輸入真實的日期,格式如 2026-10-21。",
  purposes: {
    treatment: "治療",
    emergency: "緊急情況",
    operations: "服務運營",
    payment: "付款",
    research: "研究",
    "patient-access": "您或您的代理人檢視記錄",
    audit: "審查審計記錄",
  },
};

const hi: LogFormStrings = {
  filterTitle: "लॉग को सीमित करें",
  zone: "यहाँ दिन और समय आपके समय क्षेत्र में हैं: {zone}।",
  from: "से (दिन)",
  to: "तक और उसमें शामिल (दिन)",
  by: "कौन",
  byAny: "कोई भी",
  byYou: "केवल मैं",
  byStaff: "केवल अन्य लोग",
  outcome: "परिणाम",
  outcomeAny: "सभी",
  refusedOnly: "केवल अस्वीकृत प्रयास",
  okOnly: "केवल सफल",
  purposeFilter: "उद्देश्य",
  purposeAny: "कोई भी उद्देश्य",
  apply: "लागू करें",
  clear: "साफ़ करें",
  download: "CSV फ़ाइल के रूप में डाउनलोड करें (सबसे हाल की 1000 प्रविष्टियाँ तक)",
  downloadCut:
    "फ़ाइल में केवल सबसे हाल की 1000 प्रविष्टियाँ हैं। पुरानी प्रविष्टियों के लिए दिनों को सीमित करें।",
  badDay: "2026-10-21 जैसे असली दिन लिखें।",
  purposes: {
    treatment: "उपचार",
    emergency: "आपातकाल",
    operations: "सेवा का संचालन",
    payment: "भुगतान",
    research: "अनुसंधान",
    "patient-access": "आप या आपके प्रतिनिधि द्वारा रिकॉर्ड देखना",
    audit: "ऑडिट ट्रेल की समीक्षा",
  },
};

const ar: LogFormStrings = {
  filterTitle: "تضييق السجل",
  zone: "الأيام والأوقات هنا بحسب منطقتك الزمنية: {zone}.",
  from: "من (يوم)",
  to: "حتى (يوم) ضمناً",
  by: "من",
  byAny: "أي شخص",
  byYou: "أنا فقط",
  byStaff: "الآخرون فقط",
  outcome: "النتيجة",
  outcomeAny: "الكل",
  refusedOnly: "المحاولات المرفوضة فقط",
  okOnly: "الناجحة فقط",
  purposeFilter: "الغرض",
  purposeAny: "أي غرض",
  apply: "تطبيق",
  clear: "مسح",
  download: "تنزيل كملف CSV (حتى أحدث 1000 إدخال)",
  downloadCut:
    "يحتوي الملف على أحدث 1000 إدخال فقط. ضيّق الأيام للحصول على الإدخالات الأقدم.",
  badDay: "استخدم أياماً حقيقية مكتوبة مثل 2026-10-21.",
  purposes: {
    treatment: "العلاج",
    emergency: "الطوارئ",
    operations: "تشغيل الخدمة",
    payment: "الدفع",
    research: "البحث",
    "patient-access": "أنت أو وكيلك تطّلع على السجل",
    audit: "مراجعة سجل التدقيق",
  },
};

// Welsh has a full table (`strings.cy.ts`, also machine-written and unreviewed); the form reads it.
const cy: LogFormStrings = fromTable(CY);

/** Machine-written, not reviewed. `de-de` reads as `de-001`, and `zh-cn` as `zh-001` (simplified); `zh-tw` has its own (traditional). */
const da: LogFormStrings = {
  filterTitle: "Indsnævr loggen",
  zone: "Dage og tidspunkter her er i din tidszone: {zone}.",
  from: "Fra (dag)",
  to: "Til og med (dag)",
  by: "Hvem",
  byAny: "Enhver",
  byYou: "Kun mig",
  byStaff: "Kun andre",
  outcome: "Udfald",
  outcomeAny: "Alle",
  refusedOnly: "Kun afviste forsøg",
  okOnly: "Kun lykkedes",
  purposeFilter: "Formål",
  purposeAny: "Ethvert formål",
  apply: "Anvend",
  clear: "Ryd",
  download: "Download som en CSV-fil (op til de 1000 seneste poster)",
  downloadCut:
    "Filen indeholder kun de 1000 seneste poster. Indsnævr dagene for at få ældre.",
  badDay: "Brug rigtige dage skrevet som 2026-10-21.",
  purposes: {
    treatment: "Behandling",
    emergency: "Nødsituation",
    operations: "Drift af tjenesten",
    payment: "Betaling",
    research: "Forskning",
    "patient-access": "Du eller din stedfortræder ser på journalen",
    audit: "Gennemgang af revisionssporet",
  },
};

const it: LogFormStrings = {
  filterTitle: "Restringi il registro",
  zone: "I giorni e gli orari qui sono nel tuo fuso orario: {zone}.",
  from: "Dal (giorno)",
  to: "Fino al giorno incluso",
  by: "Chi",
  byAny: "Chiunque",
  byYou: "Solo io",
  byStaff: "Solo gli altri",
  outcome: "Esito",
  outcomeAny: "Tutti",
  refusedOnly: "Solo i tentativi rifiutati",
  okOnly: "Solo quelli riusciti",
  purposeFilter: "Finalità",
  purposeAny: "Qualsiasi finalità",
  apply: "Applica",
  clear: "Cancella",
  download: "Scarica come file CSV (fino alle 1000 voci più recenti)",
  downloadCut:
    "Il file contiene solo le 1000 voci più recenti. Restringi i giorni per ottenere quelle più vecchie.",
  badDay: "Usa giorni reali scritti come 2026-10-21.",
  purposes: {
    treatment: "Cura",
    emergency: "Emergenza",
    operations: "Gestione del servizio",
    payment: "Pagamento",
    research: "Ricerca",
    "patient-access": "Tu o il tuo delegato che consultate la cartella",
    audit: "Esame del registro di audit",
  },
};

const ur: LogFormStrings = {
  filterTitle: "رسائی کے لاگ کو محدود کریں",
  zone: "یہاں دن اور وقت آپ کے ٹائم زون میں ہیں: {zone}۔",
  from: "کہاں سے (دن)",
  to: "کہاں تک اور بشمول (دن)",
  by: "کون",
  byAny: "کوئی بھی",
  byYou: "صرف میں",
  byStaff: "صرف دوسرے",
  outcome: "نتیجہ",
  outcomeAny: "سب",
  refusedOnly: "صرف مسترد کوششیں",
  okOnly: "صرف کامیاب",
  purposeFilter: "مقصد",
  purposeAny: "کوئی بھی مقصد",
  apply: "لاگو کریں",
  clear: "صاف کریں",
  download: "CSV فائل کے طور پر ڈاؤن لوڈ کریں (سب سے حالیہ 1000 اندراجات تک)",
  downloadCut:
    "فائل میں صرف سب سے حالیہ 1000 اندراجات ہیں۔ پرانے حاصل کرنے کے لیے دنوں کو محدود کریں۔",
  badDay: "حقیقی دن استعمال کریں جو 2026-10-21 کی طرح لکھے ہوں۔",
  purposes: {
    treatment: "علاج",
    emergency: "ہنگامی صورت",
    operations: "سروس چلانا",
    payment: "ادائیگی",
    research: "تحقیق",
    "patient-access": "آپ یا آپ کا نمائندہ ریکارڈ دیکھ رہا ہے",
    audit: "آڈٹ ٹریل کا جائزہ",
  },
};

export const LOG_FORM: Partial<Record<Locale, LogFormStrings>> = {
  "ar-001": ar,
  "ar-dz": ar,
  "ar-eg": ar,
  "cy-001": cy,
  "cy-ar": cy,
  "cy-gb": cy,
  "de-001": de,
  "de-de": de,
  "de-at": de,
  "es-001": es,
  "es-es": es,
  "es-mx": es,
  "fr-001": fr,
  "fr-ca": fr,
  "fr-fr": fr,
  "hi-001": hi,
  "hi-in": hi,
  "hi-np": hi,
  "id-001": id,
  "id-id": id,
  "id-my": id,
  "ja-001": ja,
  "ja-jp": ja,
  "ko-001": ko,
  "ko-kr": ko,
  "sw-001": sw,
  "sw-tz": sw,
  "sv-001": sv,
  "sv-se": sv,
  "nl-001": nl,
  "nl-nl": nl,
  "pt-001": pt,
  "pt-br": pt,
  "pt-pt": pt,
  "ur-001": ur,
  "da-001": da,
  "it-001": it,
  "it-it": it,
  "vi-001": vi,
  "vi-vn": vi,
  "bn-001": bn,
  "bn-bd": bn,
  "bn-in": bn,
  "ru-001": ru,
  "ru-by": ru,
  "ru-ru": ru,
  "zh-001": zh,
  "zh-cn": zh,
  "zh-tw": zhtw,
};

/** The filter form's words in `locale`, English where there is no translation. */
export function logFormStrings(locale: Locale): LogFormStrings {
  return LOG_FORM[locale] ?? LOG_FORM[baseLocale(locale)] ?? en;
}

export { en as LOG_FORM_ENGLISH };

// The reasons a link cannot be automatic (CQ-38), in the words of each locale. The matcher sends each
// reason as a code with its numbers (`conflict_codes`) beside its English text; the page translates the
// code and falls back to the English text for anything it does not know.
//
// MACHINE-WRITTEN, not reviewed by any speaker, and this is clinical wording (a registrar reads it
// when two records may be one person): do not call it reviewed until a clinician who speaks the
// language has read it (hazard H-001).
export const CONFLICT_KEYS = [
  "differentNationalNumbers",
  "sameNationalNumberDifferentBirthDates",
  "sameNationalNumberDifferentNames",
  "differentIhis",
  "sameIhiDifferentBirthDates",
  "sameIhiDifferentNames",
  "namesSoundAlike",
  "namesSwapped",
  "extraGivenName",
  "fieldUnavailable",
  "fieldBelowMinimum",
  "evidenceThin",
  "noSharedIdentifier",
  "temporaryIdentity",
  "givenName",
  "familyName",
  "birthDate",
  "notSamePerson",
] as const;
export type ConflictWords = Record<(typeof CONFLICT_KEYS)[number], string>;

export const CONFLICT_ENGLISH: ConflictWords = {
  differentNationalNumbers: "different verified national health numbers",
  sameNationalNumberDifferentBirthDates:
    "same national health number but different birth dates",
  sameNationalNumberDifferentNames:
    "same national health number but different names",
  differentIhis: "different verified IHIs",
  sameIhiDifferentBirthDates: "same IHI but different birth dates",
  sameIhiDifferentNames: "same IHI but different names",
  namesSoundAlike: "names sound alike but are spelled differently",
  namesSwapped: "given and family names appear swapped",
  extraGivenName: "one record has a given name the other lacks",
  fieldUnavailable: "{field} not available to confirm the link",
  fieldBelowMinimum: "{field} similarity {similarity} below {minimum}",
  evidenceThin: "only {percent}% of the evidence is present",
  noSharedIdentifier:
    "no verified identifier is shared, so a person must decide",
  temporaryIdentity:
    "a temporary identity's names and birth date are not evidence",
  givenName: "given name",
  familyName: "family name",
  birthDate: "birth date",
  notSamePerson: "These do not look like the same person:",
};

const conflict_de: ConflictWords = {
  differentNationalNumbers:
    "unterschiedliche geprüfte nationale Gesundheitsnummern",
  sameNationalNumberDifferentBirthDates:
    "gleiche nationale Gesundheitsnummer, aber unterschiedliche Geburtsdaten",
  sameNationalNumberDifferentNames:
    "gleiche nationale Gesundheitsnummer, aber unterschiedliche Namen",
  differentIhis: "unterschiedliche geprüfte IHI",
  sameIhiDifferentBirthDates: "gleiche IHI, aber unterschiedliche Geburtsdaten",
  sameIhiDifferentNames: "gleiche IHI, aber unterschiedliche Namen",
  namesSoundAlike:
    "Namen klingen ähnlich, sind aber unterschiedlich geschrieben",
  namesSwapped: "Vor- und Nachname scheinen vertauscht",
  extraGivenName: "ein Datensatz hat einen Vornamen, der dem anderen fehlt",
  fieldUnavailable: "{field} nicht verfügbar, um die Verknüpfung zu bestätigen",
  fieldBelowMinimum: "{field}: Ähnlichkeit {similarity} unter {minimum}",
  evidenceThin: "nur {percent} % der Hinweise sind vorhanden",
  noSharedIdentifier:
    "keine geprüfte Kennung stimmt überein, daher muss eine Person entscheiden",
  temporaryIdentity:
    "Namen und Geburtsdatum einer vorläufigen Identität sind kein Nachweis",
  givenName: "Vorname",
  familyName: "Nachname",
  birthDate: "Geburtsdatum",
  notSamePerson: "Das scheinen nicht dieselben Personen zu sein:",
};

const conflict_es: ConflictWords = {
  differentNationalNumbers:
    "números sanitarios nacionales verificados distintos",
  sameNationalNumberDifferentBirthDates:
    "mismo número sanitario nacional pero fechas de nacimiento distintas",
  sameNationalNumberDifferentNames:
    "mismo número sanitario nacional pero nombres distintos",
  differentIhis: "IHI verificados distintos",
  sameIhiDifferentBirthDates: "mismo IHI pero fechas de nacimiento distintas",
  sameIhiDifferentNames: "mismo IHI pero nombres distintos",
  namesSoundAlike: "los nombres suenan parecido pero se escriben distinto",
  namesSwapped: "el nombre y el apellido parecen intercambiados",
  extraGivenName: "un registro tiene un nombre de pila que el otro no tiene",
  fieldUnavailable: "{field} no disponible para confirmar el vínculo",
  fieldBelowMinimum: "{field}: similitud {similarity} por debajo de {minimum}",
  evidenceThin: "solo el {percent} % de la evidencia está presente",
  noSharedIdentifier:
    "no se comparte ningún identificador verificado, por lo que debe decidir una persona",
  temporaryIdentity:
    "los nombres y la fecha de nacimiento de una identidad temporal no son prueba",
  givenName: "nombre de pila",
  familyName: "apellido",
  birthDate: "fecha de nacimiento",
  notSamePerson: "No parecen ser la misma persona:",
};

const conflict_fr: ConflictWords = {
  differentNationalNumbers: "numéros de santé nationaux vérifiés différents",
  sameNationalNumberDifferentBirthDates:
    "même numéro de santé national mais dates de naissance différentes",
  sameNationalNumberDifferentNames:
    "même numéro de santé national mais noms différents",
  differentIhis: "IHI vérifiés différents",
  sameIhiDifferentBirthDates: "même IHI mais dates de naissance différentes",
  sameIhiDifferentNames: "même IHI mais noms différents",
  namesSoundAlike:
    "les noms se prononcent de façon proche mais s'écrivent différemment",
  namesSwapped: "le prénom et le nom semblent inversés",
  extraGivenName: "un dossier a un prénom que l'autre n'a pas",
  fieldUnavailable: "{field} non disponible pour confirmer le lien",
  fieldBelowMinimum: "{field} : similarité {similarity} inférieure à {minimum}",
  evidenceThin: "seulement {percent} % des éléments sont présents",
  noSharedIdentifier:
    "aucun identifiant vérifié n'est commun, une personne doit donc décider",
  temporaryIdentity:
    "les noms et la date de naissance d'une identité temporaire ne constituent pas une preuve",
  givenName: "prénom",
  familyName: "nom de famille",
  birthDate: "date de naissance",
  notSamePerson: "Ce ne semble pas être la même personne :",
};

const conflict_ru: ConflictWords = {
  differentNationalNumbers:
    "разные проверенные национальные номера медицинского страхования",
  sameNationalNumberDifferentBirthDates:
    "один и тот же национальный номер медицинского страхования, но разные даты рождения",
  sameNationalNumberDifferentNames:
    "один и тот же национальный номер медицинского страхования, но разные имена",
  differentIhis: "разные проверенные IHI",
  sameIhiDifferentBirthDates: "один и тот же IHI, но разные даты рождения",
  sameIhiDifferentNames: "один и тот же IHI, но разные имена",
  namesSoundAlike: "имена звучат похоже, но пишутся по-разному",
  namesSwapped: "имя и фамилия, похоже, поменяны местами",
  extraGivenName: "в одной карте есть имя, которого нет в другой",
  fieldUnavailable: "{field} недоступно для подтверждения связи",
  fieldBelowMinimum: "{field}: сходство {similarity} ниже {minimum}",
  evidenceThin: "присутствует только {percent}% данных",
  noSharedIdentifier:
    "нет общего проверенного идентификатора, поэтому решать должен человек",
  temporaryIdentity:
    "имена и дата рождения во временной идентификации не являются доказательством",
  givenName: "имя",
  familyName: "фамилия",
  birthDate: "дата рождения",
  notSamePerson: "Это не похоже на одного и того же человека:",
};

const conflict_bn: ConflictWords = {
  differentNationalNumbers: "যাচাই করা জাতীয় স্বাস্থ্য নম্বর ভিন্ন",
  sameNationalNumberDifferentBirthDates:
    "জাতীয় স্বাস্থ্য নম্বর একই কিন্তু জন্মতারিখ ভিন্ন",
  sameNationalNumberDifferentNames: "জাতীয় স্বাস্থ্য নম্বর একই কিন্তু নাম ভিন্ন",
  differentIhis: "যাচাই করা IHI ভিন্ন",
  sameIhiDifferentBirthDates: "IHI একই কিন্তু জন্মতারিখ ভিন্ন",
  sameIhiDifferentNames: "IHI একই কিন্তু নাম ভিন্ন",
  namesSoundAlike: "নামের উচ্চারণ কাছাকাছি কিন্তু বানান ভিন্ন",
  namesSwapped: "নাম ও পদবি অদলবদল হয়েছে বলে মনে হচ্ছে",
  extraGivenName: "একটি নথিতে এমন একটি নাম আছে যা অন্যটিতে নেই",
  fieldUnavailable: "{field} সংযোগ নিশ্চিত করার জন্য পাওয়া যায়নি",
  fieldBelowMinimum: "{field}: সাদৃশ্য {similarity}, যা {minimum}-এর নিচে",
  evidenceThin: "প্রমাণের মাত্র {percent}% আছে",
  noSharedIdentifier:
    "কোনো সাধারণ যাচাই করা শনাক্তকারী নেই, তাই একজন ব্যক্তিকে সিদ্ধান্ত নিতে হবে",
  temporaryIdentity: "অস্থায়ী পরিচয়ের নাম ও জন্মতারিখ প্রমাণ নয়",
  givenName: "নাম",
  familyName: "পদবি",
  birthDate: "জন্মতারিখ",
  notSamePerson: "এঁদের একই ব্যক্তি বলে মনে হচ্ছে না:",
};

const conflict_id: ConflictWords = {
  differentNationalNumbers:
    "Nomor kesehatan nasional yang diverifikasi berbeda",
  sameNationalNumberDifferentBirthDates:
    "Nomor kesehatan nasional sama tetapi tanggal lahir berbeda",
  sameNationalNumberDifferentNames:
    "Nomor kesehatan nasional sama tetapi nama berbeda",
  differentIhis: "IHI yang diverifikasi berbeda",
  sameIhiDifferentBirthDates: "IHI sama tetapi tanggal lahir berbeda",
  sameIhiDifferentNames: "IHI sama tetapi nama berbeda",
  namesSoundAlike: "Nama terdengar mirip tetapi ejaannya berbeda",
  namesSwapped: "Nama depan dan nama keluarga tampaknya tertukar",
  extraGivenName: "Satu rekam memiliki nama yang tidak ada pada rekam lainnya",
  fieldUnavailable: "{field} tidak tersedia untuk mengonfirmasi penghubungan",
  fieldBelowMinimum: "{field}: kemiripan {similarity}, di bawah {minimum}",
  evidenceThin: "Hanya {percent}% bukti yang tersedia",
  noSharedIdentifier:
    "Tidak ada pengenal terverifikasi yang sama, jadi seseorang harus memutuskan",
  temporaryIdentity:
    "Nama dan tanggal lahir identitas sementara bukanlah bukti",
  givenName: "Nama depan",
  familyName: "Nama keluarga",
  birthDate: "Tanggal lahir",
  notSamePerson: "Keduanya tampaknya bukan orang yang sama:",
};

const conflict_ja: ConflictWords = {
  differentNationalNumbers: "確認済みの国民健康番号が異なります",
  sameNationalNumberDifferentBirthDates:
    "国民健康番号は同じですが、生年月日が異なります",
  sameNationalNumberDifferentNames:
    "国民健康番号は同じですが、氏名が異なります",
  differentIhis: "確認済みの IHI が異なります",
  sameIhiDifferentBirthDates: "IHI は同じですが、生年月日が異なります",
  sameIhiDifferentNames: "IHI は同じですが、氏名が異なります",
  namesSoundAlike: "氏名の音は似ていますが、綴りが異なります",
  namesSwapped: "名と姓が入れ替わっているようです",
  extraGivenName: "一方の記録には、もう一方にない名前があります",
  fieldUnavailable: "{field} は、関連付けを確認するために利用できません",
  fieldBelowMinimum: "{field}：類似度 {similarity}、{minimum} 未満",
  evidenceThin: "利用できる証拠は {percent}% のみです",
  noSharedIdentifier:
    "共通の確認済み識別子がないため、人が判断する必要があります",
  temporaryIdentity: "仮の身元の氏名と生年月日は、証拠になりません",
  givenName: "名",
  familyName: "姓",
  birthDate: "生年月日",
  notSamePerson: "同一人物ではないようです：",
};

const conflict_ko: ConflictWords = {
  differentNationalNumbers: "확인된 국민건강번호가 서로 다릅니다",
  sameNationalNumberDifferentBirthDates:
    "국민건강번호는 같지만 생년월일이 다릅니다",
  sameNationalNumberDifferentNames: "국민건강번호는 같지만 이름이 다릅니다",
  differentIhis: "확인된 IHI가 서로 다릅니다",
  sameIhiDifferentBirthDates: "IHI는 같지만 생년월일이 다릅니다",
  sameIhiDifferentNames: "IHI는 같지만 이름이 다릅니다",
  namesSoundAlike: "이름의 발음은 비슷하지만 철자가 다릅니다",
  namesSwapped: "이름과 성이 서로 바뀐 것으로 보입니다",
  extraGivenName: "한쪽 기록에 다른 쪽에 없는 이름이 있습니다",
  fieldUnavailable: "{field}은(는) 연결을 확인하는 데 사용할 수 없습니다",
  fieldBelowMinimum: "{field}: 유사도 {similarity}, {minimum} 미만",
  evidenceThin: "사용할 수 있는 증거가 {percent}%뿐입니다",
  noSharedIdentifier:
    "공통으로 확인된 식별자가 없으므로 사람이 판단해야 합니다",
  temporaryIdentity: "임시 신원의 이름과 생년월일은 증거가 되지 않습니다",
  givenName: "이름",
  familyName: "성",
  birthDate: "생년월일",
  notSamePerson: "같은 사람이 아닌 것으로 보입니다:",
};

const conflict_sw: ConflictWords = {
  differentNationalNumbers:
    "Nambari za taifa za afya zilizothibitishwa ni tofauti",
  sameNationalNumberDifferentBirthDates:
    "Nambari ya taifa ya afya ni ile ile, lakini tarehe za kuzaliwa ni tofauti",
  sameNationalNumberDifferentNames:
    "Nambari ya taifa ya afya ni ile ile, lakini majina ni tofauti",
  differentIhis: "IHI zilizothibitishwa ni tofauti",
  sameIhiDifferentBirthDates:
    "IHI ni ile ile, lakini tarehe za kuzaliwa ni tofauti",
  sameIhiDifferentNames: "IHI ni ile ile, lakini majina ni tofauti",
  namesSoundAlike: "Majina yanasikika sawa lakini yameandikwa tofauti",
  namesSwapped: "Jina la kwanza na la ukoo yanaonekana kubadilishana",
  extraGivenName: "Rekodi moja ina jina la kwanza ambalo nyingine haina",
  fieldUnavailable: "{field} haipatikani kwa ajili ya kukagua muunganisho",
  fieldBelowMinimum: "{field}: ufanano {similarity}, chini ya {minimum}",
  evidenceThin: "Ni {percent}% pekee ya ushahidi inapatikana",
  noSharedIdentifier:
    "Hakuna kitambulisho kilichothibitishwa kinachoshirikiwa, kwa hiyo mtu lazima aamue",
  temporaryIdentity:
    "Jina na tarehe ya kuzaliwa ya utambulisho wa muda si ushahidi",
  givenName: "jina la kwanza",
  familyName: "jina la ukoo",
  birthDate: "tarehe ya kuzaliwa",
  notSamePerson: "Inaonekana si mtu yule yule:",
};

const conflict_sv: ConflictWords = {
  differentNationalNumbers:
    "De verifierade nationella hälsonumren skiljer sig åt",
  sameNationalNumberDifferentBirthDates:
    "Samma nationella hälsonummer, men olika födelsedatum",
  sameNationalNumberDifferentNames:
    "Samma nationella hälsonummer, men olika namn",
  differentIhis: "De verifierade IHI-numren skiljer sig åt",
  sameIhiDifferentBirthDates: "Samma IHI, men olika födelsedatum",
  sameIhiDifferentNames: "Samma IHI, men olika namn",
  namesSoundAlike: "Namnen låter lika men stavas olika",
  namesSwapped: "För- och efternamn verkar ha bytt plats",
  extraGivenName: "En post har ett förnamn som den andra saknar",
  fieldUnavailable: "{field} är inte tillgängligt för länkkontrollen",
  fieldBelowMinimum: "{field}: likhet {similarity}, under {minimum}",
  evidenceThin: "Endast {percent} % av underlaget är tillgängligt",
  noSharedIdentifier:
    "Ingen verifierad identifierare delas, så en person måste avgöra",
  temporaryIdentity:
    "Namnet och födelsedatumet för en tillfällig identitet är inte underlag",
  givenName: "förnamn",
  familyName: "efternamn",
  birthDate: "födelsedatum",
  notSamePerson: "Verkar inte vara samma person:",
};

const conflict_nl: ConflictWords = {
  differentNationalNumbers:
    "De geverifieerde nationale gezondheidsnummers verschillen",
  sameNationalNumberDifferentBirthDates:
    "Hetzelfde nationale gezondheidsnummer, maar verschillende geboortedatums",
  sameNationalNumberDifferentNames:
    "Hetzelfde nationale gezondheidsnummer, maar verschillende namen",
  differentIhis: "De geverifieerde IHI's verschillen",
  sameIhiDifferentBirthDates: "Dezelfde IHI, maar verschillende geboortedatums",
  sameIhiDifferentNames: "Dezelfde IHI, maar verschillende namen",
  namesSoundAlike: "De namen klinken hetzelfde maar worden anders gespeld",
  namesSwapped: "Voor- en achternaam lijken van plaats te zijn verwisseld",
  extraGivenName: "Het ene dossier heeft een voornaam die het andere mist",
  fieldUnavailable: "{field} is niet beschikbaar voor de koppelingscontrole",
  fieldBelowMinimum: "{field}: overeenkomst {similarity}, onder {minimum}",
  evidenceThin: "Slechts {percent} % van het bewijs is beschikbaar",
  noSharedIdentifier:
    "Geen geverifieerde identificatie gedeeld, dus een persoon moet beslissen",
  temporaryIdentity:
    "De naam en geboortedatum van een tijdelijke identiteit zijn geen bewijs",
  givenName: "voornaam",
  familyName: "achternaam",
  birthDate: "geboortedatum",
  notSamePerson: "Lijkt niet dezelfde persoon:",
};

const conflict_vi: ConflictWords = {
  differentNationalNumbers: "Các mã số y tế quốc gia đã xác minh khác nhau",
  sameNationalNumberDifferentBirthDates:
    "Cùng mã số y tế quốc gia, nhưng ngày sinh khác nhau",
  sameNationalNumberDifferentNames:
    "Cùng mã số y tế quốc gia, nhưng tên khác nhau",
  differentIhis: "Các IHI đã xác minh khác nhau",
  sameIhiDifferentBirthDates: "Cùng IHI, nhưng ngày sinh khác nhau",
  sameIhiDifferentNames: "Cùng IHI, nhưng tên khác nhau",
  namesSoundAlike: "Các tên phát âm giống nhau nhưng viết khác nhau",
  namesSwapped: "Họ và tên có vẻ bị đảo chỗ cho nhau",
  extraGivenName: "Một hồ sơ có một tên mà hồ sơ kia không có",
  fieldUnavailable: "{field} không có để kiểm tra liên kết",
  fieldBelowMinimum: "{field}: độ giống {similarity}, thấp hơn {minimum}",
  evidenceThin: "Chỉ có {percent} % bằng chứng",
  noSharedIdentifier:
    "Không có mã định danh đã xác minh nào dùng chung, nên một người phải quyết định",
  temporaryIdentity:
    "Tên và ngày sinh của một danh tính tạm thời không phải là bằng chứng",
  givenName: "tên",
  familyName: "họ",
  birthDate: "ngày sinh",
  notSamePerson: "Có vẻ không phải cùng một người:",
};

const conflict_pt: ConflictWords = {
  differentNationalNumbers: "Números nacionais de saúde verificados diferentes",
  sameNationalNumberDifferentBirthDates:
    "Mesmo número nacional de saúde, mas datas de nascimento diferentes",
  sameNationalNumberDifferentNames:
    "Mesmo número nacional de saúde, mas nomes diferentes",
  differentIhis: "IHIs verificados diferentes",
  sameIhiDifferentBirthDates: "Mesmo IHI, mas datas de nascimento diferentes",
  sameIhiDifferentNames: "Mesmo IHI, mas nomes diferentes",
  namesSoundAlike: "Os nomes soam parecido, mas se escrevem diferente",
  namesSwapped: "O sobrenome e o nome parecem trocados entre si",
  extraGivenName: "Um registro tem um nome que o outro não tem",
  fieldUnavailable: "{field} indisponível para verificar o vínculo",
  fieldBelowMinimum: "{field}: semelhança {similarity}, abaixo de {minimum}",
  evidenceThin: "Apenas {percent} % das evidências",
  noSharedIdentifier:
    "Nenhum identificador verificado em comum, por isso uma pessoa deve decidir",
  temporaryIdentity:
    "O nome e a data de nascimento de uma identidade temporária não são evidência",
  givenName: "nome",
  familyName: "sobrenome",
  birthDate: "data de nascimento",
  notSamePerson: "Parecem não ser a mesma pessoa:",
};

const conflict_zh: ConflictWords = {
  differentNationalNumbers: "已验证的国家健康编号不同",
  sameNationalNumberDifferentBirthDates: "国家健康编号相同但出生日期不同",
  sameNationalNumberDifferentNames: "国家健康编号相同但姓名不同",
  differentIhis: "已验证的 IHI 不同",
  sameIhiDifferentBirthDates: "IHI 相同但出生日期不同",
  sameIhiDifferentNames: "IHI 相同但姓名不同",
  namesSoundAlike: "姓名发音相近但拼写不同",
  namesSwapped: "名和姓似乎颠倒了",
  extraGivenName: "其中一条记录有另一条没有的名字",
  fieldUnavailable: "{field}不可用,无法确认关联",
  fieldBelowMinimum: "{field}相似度 {similarity} 低于 {minimum}",
  evidenceThin: "仅有 {percent}% 的证据",
  noSharedIdentifier: "没有共同的已核实标识符，因此必须由人来决定",
  temporaryIdentity: "临时身份的姓名和出生日期不作为证据",
  givenName: "名",
  familyName: "姓",
  birthDate: "出生日期",
  notSamePerson: "这看起来不是同一个人:",
};

const conflict_zhtw: ConflictWords = {
  differentNationalNumbers: "已驗證的國家健康編號不同",
  sameNationalNumberDifferentBirthDates: "國家健康編號相同但出生日期不同",
  sameNationalNumberDifferentNames: "國家健康編號相同但姓名不同",
  differentIhis: "已驗證的 IHI 不同",
  sameIhiDifferentBirthDates: "IHI 相同但出生日期不同",
  sameIhiDifferentNames: "IHI 相同但姓名不同",
  namesSoundAlike: "姓名發音相近但拼寫不同",
  namesSwapped: "名和姓似乎顛倒了",
  extraGivenName: "其中一條記錄有另一條沒有的名字",
  fieldUnavailable: "{field}不可用,無法確認關聯",
  fieldBelowMinimum: "{field}相似度 {similarity} 低於 {minimum}",
  evidenceThin: "僅有 {percent}% 的證據",
  noSharedIdentifier: "沒有共同的已核實識別符號，因此必須由人來決定",
  temporaryIdentity: "臨時身份的姓名和出生日期不作為證據",
  givenName: "名",
  familyName: "姓",
  birthDate: "出生日期",
  notSamePerson: "這看起來不是同一個人:",
};

const conflict_hi: ConflictWords = {
  differentNationalNumbers: "सत्यापित राष्ट्रीय स्वास्थ्य नंबर अलग हैं",
  sameNationalNumberDifferentBirthDates:
    "राष्ट्रीय स्वास्थ्य नंबर वही है लेकिन जन्म तिथियाँ अलग हैं",
  sameNationalNumberDifferentNames: "राष्ट्रीय स्वास्थ्य नंबर वही है लेकिन नाम अलग हैं",
  differentIhis: "सत्यापित IHI अलग-अलग हैं",
  sameIhiDifferentBirthDates: "IHI वही है लेकिन जन्म तिथियाँ अलग हैं",
  sameIhiDifferentNames: "IHI वही है लेकिन नाम अलग हैं",
  namesSoundAlike: "नाम सुनने में मिलते हैं लेकिन वर्तनी अलग है",
  namesSwapped: "पहला और अंतिम नाम आपस में बदले हुए लगते हैं",
  extraGivenName: "एक रिकॉर्ड में एक पहला नाम है जो दूसरे में नहीं है",
  fieldUnavailable: "लिंक की पुष्टि के लिए {field} उपलब्ध नहीं है",
  fieldBelowMinimum: "{field} समानता {similarity}, {minimum} से कम",
  evidenceThin: "केवल {percent}% प्रमाण मौजूद हैं",
  noSharedIdentifier:
    "कोई सत्यापित पहचानकर्ता साझा नहीं है, इसलिए किसी व्यक्ति को निर्णय लेना होगा",
  temporaryIdentity: "अस्थायी पहचान के नाम और जन्म तिथि प्रमाण नहीं हैं",
  givenName: "पहला नाम",
  familyName: "अंतिम नाम",
  birthDate: "जन्म तिथि",
  notSamePerson: "ये एक ही व्यक्ति नहीं लगते:",
};

const conflict_ar: ConflictWords = {
  differentNationalNumbers: "أرقام الصحة الوطنية الموثّقة مختلفة",
  sameNationalNumberDifferentBirthDates:
    "رقم الصحة الوطني نفسه لكن تواريخ الميلاد مختلفة",
  sameNationalNumberDifferentNames: "رقم الصحة الوطني نفسه لكن الأسماء مختلفة",
  differentIhis: "رقما IHI موثّقان مختلفان",
  sameIhiDifferentBirthDates: "رقم IHI نفسه لكن تواريخ الميلاد مختلفة",
  sameIhiDifferentNames: "رقم IHI نفسه لكن الأسماء مختلفة",
  namesSoundAlike: "الأسماء متشابهة في النطق لكنها مكتوبة بشكل مختلف",
  namesSwapped: "يبدو أن الاسم الأول واسم العائلة متبادلان",
  extraGivenName: "في أحد السجلين اسم أول ليس في الآخر",
  fieldUnavailable: "{field} غير متوفر لتأكيد الربط",
  fieldBelowMinimum: "{field}: التشابه {similarity} أقل من {minimum}",
  evidenceThin: "تتوفر {percent}% فقط من الأدلة",
  noSharedIdentifier: "لا يوجد معرّف مشترك تم التحقق منه، لذا يجب أن يقرر شخص",
  temporaryIdentity: "أسماء الهوية المؤقتة وتاريخ ميلادها ليست دليلًا",
  givenName: "الاسم الأول",
  familyName: "اسم العائلة",
  birthDate: "تاريخ الميلاد",
  notSamePerson: "لا يبدو أنهما الشخص نفسه:",
};

const conflict_cy: ConflictWords = {
  differentNationalNumbers: "rhifau iechyd cenedlaethol gwiriedig gwahanol",
  sameNationalNumberDifferentBirthDates:
    "yr un rhif iechyd cenedlaethol ond dyddiadau geni gwahanol",
  sameNationalNumberDifferentNames:
    "yr un rhif iechyd cenedlaethol ond enwau gwahanol",
  differentIhis: "IHI wedi'u gwirio gwahanol",
  sameIhiDifferentBirthDates: "yr un IHI ond dyddiadau geni gwahanol",
  sameIhiDifferentNames: "yr un IHI ond enwau gwahanol",
  namesSoundAlike: "mae'r enwau'n swnio'n debyg ond wedi'u sillafu'n wahanol",
  namesSwapped: "mae'n ymddangos bod yr enw cyntaf a'r cyfenw wedi'u cyfnewid",
  extraGivenName: "mae gan un cofnod enw cyntaf nad yw ar y llall",
  fieldUnavailable: "nid yw {field} ar gael i gadarnhau'r cyswllt",
  fieldBelowMinimum: "{field}: tebygrwydd {similarity} o dan {minimum}",
  evidenceThin: "dim ond {percent}% o'r dystiolaeth sy'n bresennol",
  noSharedIdentifier:
    "nid oes dynodydd wedi'i ddilysu yn gyffredin, felly rhaid i berson benderfynu",
  temporaryIdentity:
    "nid yw enwau a dyddiad geni hunaniaeth dros dro yn dystiolaeth",
  givenName: "enw cyntaf",
  familyName: "cyfenw",
  birthDate: "dyddiad geni",
  notSamePerson: "Nid yw'r rhain yn edrych fel yr un person:",
};

/** Machine-written, not reviewed. `de-de` reads as `de-001`, and `zh-cn` as `zh-001` (simplified); `zh-tw` has its own (traditional). */
const conflict_da: ConflictWords = {
  differentNationalNumbers:
    "De verificerede nationale sundhedsnumre er forskellige",
  sameNationalNumberDifferentBirthDates:
    "Samme nationale sundhedsnummer, men forskellige fødselsdatoer",
  sameNationalNumberDifferentNames:
    "Samme nationale sundhedsnummer, men forskellige navne",
  differentIhis: "De verificerede IHI-numre er forskellige",
  sameIhiDifferentBirthDates: "Samme IHI, men forskellige fødselsdatoer",
  sameIhiDifferentNames: "Samme IHI, men forskellige navne",
  namesSoundAlike: "Navnene lyder ens, men staves forskelligt",
  namesSwapped: "For- og efternavn ser ud til at være byttet om",
  extraGivenName: "Den ene post har et fornavn, som den anden mangler",
  fieldUnavailable: "{field} er ikke tilgængelig for koblingskontrollen",
  fieldBelowMinimum: "{field}: lighed {similarity}, under {minimum}",
  evidenceThin: "Kun {percent} % af grundlaget er tilgængeligt",
  noSharedIdentifier:
    "Ingen verificeret identifikator er fælles, så en person må afgøre det",
  temporaryIdentity:
    "Navnet og fødselsdatoen for en midlertidig identitet er ikke grundlag",
  givenName: "fornavn",
  familyName: "efternavn",
  birthDate: "fødselsdato",
  notSamePerson: "Ser ikke ud til at være den samme person:",
};

const conflict_it: ConflictWords = {
  differentNationalNumbers:
    "I numeri sanitari nazionali verificati sono diversi",
  sameNationalNumberDifferentBirthDates:
    "Stesso numero sanitario nazionale, ma date di nascita diverse",
  sameNationalNumberDifferentNames:
    "Stesso numero sanitario nazionale, ma nomi diversi",
  differentIhis: "Gli IHI verificati sono diversi",
  sameIhiDifferentBirthDates: "Stesso IHI, ma date di nascita diverse",
  sameIhiDifferentNames: "Stesso IHI, ma nomi diversi",
  namesSoundAlike: "I nomi suonano uguali ma sono scritti in modo diverso",
  namesSwapped: "Nome e cognome sembrano scambiati",
  extraGivenName: "Un record ha un nome che l'altro non ha",
  fieldUnavailable:
    "{field} non è disponibile per il controllo del collegamento",
  fieldBelowMinimum: "{field}: somiglianza {similarity}, sotto {minimum}",
  evidenceThin: "È disponibile solo il {percent}% degli elementi di prova",
  noSharedIdentifier:
    "Nessun identificativo verificato è in comune, quindi deve decidere una persona",
  temporaryIdentity:
    "Il nome e la data di nascita di un'identità temporanea non sono una base",
  givenName: "nome",
  familyName: "cognome",
  birthDate: "data di nascita",
  notSamePerson: "Non sembra essere la stessa persona:",
};

const conflict_ur: ConflictWords = {
  differentNationalNumbers: "تصدیق شدہ قومی صحت نمبر مختلف ہیں",
  sameNationalNumberDifferentBirthDates:
    "قومی صحت نمبر وہی ہے لیکن تاریخ پیدائش مختلف ہیں",
  sameNationalNumberDifferentNames: "قومی صحت نمبر وہی ہے لیکن نام مختلف ہیں",
  differentIhis: "تصدیق شدہ IHI مختلف ہیں",
  sameIhiDifferentBirthDates: "IHI وہی ہے لیکن تاریخ پیدائش مختلف ہیں",
  sameIhiDifferentNames: "IHI وہی ہے لیکن نام مختلف ہیں",
  namesSoundAlike: "نام ایک جیسے سنائی دیتے ہیں لیکن مختلف لکھے جاتے ہیں",
  namesSwapped: "خاندانی نام اور دیا گیا نام آپس میں بدلے ہوئے لگتے ہیں",
  extraGivenName: "ایک ریکارڈ میں ایک نام ہے جو دوسرے میں نہیں",
  fieldUnavailable: "{field} لنک جانچنے کے لیے دستیاب نہیں",
  fieldBelowMinimum: "{field}: مماثلت {similarity}، {minimum} سے کم",
  evidenceThin: "ثبوت کا صرف {percent} %",
  noSharedIdentifier:
    "کوئی تصدیق شدہ مشترک شناختی نشان نہیں، اس لیے کسی شخص کو فیصلہ کرنا ہوگا",
  temporaryIdentity: "عارضی شناخت کا نام اور تاریخ پیدائش ثبوت نہیں ہیں",
  givenName: "دیا گیا نام",
  familyName: "خاندانی نام",
  birthDate: "تاریخ پیدائش",
  notSamePerson: "ایسا لگتا ہے کہ یہ ایک ہی شخص نہیں ہیں:",
};

export const CONFLICT_WORDS: Partial<Record<Locale, ConflictWords>> = {
  "ar-001": conflict_ar,
  "ar-dz": conflict_ar,
  "ar-eg": conflict_ar,
  "cy-001": conflict_cy,
  "cy-ar": conflict_cy,
  "cy-gb": conflict_cy,
  "de-001": conflict_de,
  "de-de": conflict_de,
  "de-at": conflict_de,
  "es-001": conflict_es,
  "es-es": conflict_es,
  "es-mx": conflict_es,
  "fr-001": conflict_fr,
  "fr-ca": conflict_fr,
  "fr-fr": conflict_fr,
  "hi-001": conflict_hi,
  "hi-in": conflict_hi,
  "hi-np": conflict_hi,
  "id-001": conflict_id,
  "id-id": conflict_id,
  "id-my": conflict_id,
  "ja-001": conflict_ja,
  "ja-jp": conflict_ja,
  "ko-001": conflict_ko,
  "ko-kr": conflict_ko,
  "sw-001": conflict_sw,
  "sw-tz": conflict_sw,
  "sv-001": conflict_sv,
  "sv-se": conflict_sv,
  "nl-001": conflict_nl,
  "nl-nl": conflict_nl,
  "pt-001": conflict_pt,
  "pt-br": conflict_pt,
  "pt-pt": conflict_pt,
  "ur-001": conflict_ur,
  "da-001": conflict_da,
  "it-001": conflict_it,
  "it-it": conflict_it,
  "vi-001": conflict_vi,
  "vi-vn": conflict_vi,
  "bn-001": conflict_bn,
  "bn-bd": conflict_bn,
  "bn-in": conflict_bn,
  "ru-001": conflict_ru,
  "ru-by": conflict_ru,
  "ru-ru": conflict_ru,
  "zh-001": conflict_zh,
  "zh-cn": conflict_zh,
  "zh-tw": conflict_zhtw,
};

/** The conflict words for `locale`, English where there is no translation. */
export function conflictWords(locale: Locale): ConflictWords {
  return (
    CONFLICT_WORDS[locale] ??
    CONFLICT_WORDS[baseLocale(locale)] ??
    CONFLICT_ENGLISH
  );
}

/** The refusals to merge or unmerge (CQ-38); `{id}` is the other record. Machine-written, not reviewed. */
export type RefusalWords = Record<
  | "reasonRequired"
  | "sameRecord"
  | "drillAndReal"
  | "notMerged"
  | "sourceAlreadyMerged"
  | "targetAlreadyMerged"
  | "chainTooLong",
  string
>;

export const REFUSAL_ENGLISH: RefusalWords = {
  reasonRequired: "A reason is required.",
  sameRecord: "A record cannot be merged into itself.",
  drillAndReal: "A drill record and a real record can never be merged.",
  notMerged: "That record is not currently merged into this one.",
  sourceAlreadyMerged: "The record to merge away was already merged into {id}.",
  targetAlreadyMerged:
    "The surviving record was itself merged into {id}: merge into that one.",
  chainTooLong:
    "That would make a chain of more than 16 merges, which could not be read: undo a merge first.",
};

const refusal_de: RefusalWords = {
  reasonRequired: "Ein Grund ist erforderlich.",
  sameRecord:
    "Ein Datensatz kann nicht mit sich selbst zusammengeführt werden.",
  drillAndReal:
    "Ein Übungsdatensatz und ein echter Datensatz dürfen nie zusammengeführt werden.",
  notMerged: "Dieser Datensatz ist derzeit nicht in diesen zusammengeführt.",
  sourceAlreadyMerged:
    "Der aufzulösende Datensatz wurde bereits mit {id} zusammengeführt.",
  targetAlreadyMerged:
    "Der bestehende Datensatz wurde selbst mit {id} zusammengeführt: führen Sie mit diesem zusammen.",
  chainTooLong:
    "Das ergäbe eine Kette von mehr als 16 Zusammenführungen, die nicht gelesen werden könnte: Machen Sie zuerst eine Zusammenführung rückgängig.",
};

const refusal_es: RefusalWords = {
  reasonRequired: "Se requiere un motivo.",
  sameRecord: "Un registro no puede fusionarse consigo mismo.",
  drillAndReal:
    "Un registro de simulacro y un registro real nunca pueden fusionarse.",
  notMerged: "Ese registro no está fusionado actualmente con este.",
  sourceAlreadyMerged:
    "El registro que se iba a fusionar ya estaba fusionado con {id}.",
  targetAlreadyMerged:
    "El registro que se conserva ya fue fusionado con {id}: fusione con ese.",
  chainTooLong:
    "Esto crearía una cadena de más de 16 fusiones, que no se podría leer: deshaga primero una fusión.",
};

const refusal_fr: RefusalWords = {
  reasonRequired: "Un motif est obligatoire.",
  sameRecord: "Un dossier ne peut pas être fusionné avec lui-même.",
  drillAndReal:
    "Un dossier d'exercice et un dossier réel ne peuvent jamais être fusionnés.",
  notMerged: "Ce dossier n'est pas actuellement fusionné avec celui-ci.",
  sourceAlreadyMerged: "Le dossier à fusionner a déjà été fusionné avec {id}.",
  targetAlreadyMerged:
    "Le dossier conservé a lui-même été fusionné avec {id} : fusionnez avec celui-là.",
  chainTooLong:
    "Cela créerait une chaîne de plus de 16 fusions, illisible : annulez d'abord une fusion.",
};

const refusal_ru: RefusalWords = {
  reasonRequired: "Причина обязательна.",
  sameRecord: "Карту нельзя объединить с самой собой.",
  drillAndReal: "Учебную карту и реальную карту никогда нельзя объединять.",
  notMerged: "Эта карта в настоящее время не объединена с этой.",
  sourceAlreadyMerged: "Объединяемая карта уже объединена с {id}.",
  targetAlreadyMerged:
    "Основная карта сама объединена с {id}: объедините с той.",
  chainTooLong:
    "Получится цепочка более чем из 16 объединений, которую нельзя прочитать: сначала отмените одно объединение.",
};

const refusal_bn: RefusalWords = {
  reasonRequired: "একটি কারণ আবশ্যক।",
  sameRecord: "একটি নথি নিজের সঙ্গে একীভূত করা যায় না।",
  drillAndReal: "মহড়ার নথি ও প্রকৃত নথি কখনও একীভূত করা যায় না।",
  notMerged: "ওই নথি এখন এই নথির সঙ্গে একীভূত নয়।",
  sourceAlreadyMerged: "যে নথি একীভূত করার কথা, তা ইতিমধ্যে {id}-এর সঙ্গে একীভূত।",
  targetAlreadyMerged:
    "অবশিষ্ট নথিটি নিজেই {id}-এর সঙ্গে একীভূত: সেটির সঙ্গে একীভূত করুন।",
  chainTooLong:
    "এতে ১৬টির বেশি একীকরণের শৃঙ্খল তৈরি হবে, যা পড়া যাবে না: আগে একটি একীকরণ বাতিল করুন।",
};

const refusal_id: RefusalWords = {
  reasonRequired: "Alasan wajib diisi.",
  sameRecord: "Sebuah rekam tidak dapat digabungkan dengan dirinya sendiri.",
  drillAndReal:
    "Rekam latihan dan rekam sungguhan tidak boleh pernah digabungkan.",
  notMerged: "Rekam itu saat ini tidak digabungkan ke rekam ini.",
  sourceAlreadyMerged: "Rekam yang akan digabungkan sudah digabungkan ke {id}.",
  targetAlreadyMerged:
    "Rekam yang tersisa itu sendiri sudah digabungkan ke {id}: gabungkan ke rekam tersebut.",
  chainTooLong:
    "Ini akan membuat rantai lebih dari 16 penggabungan yang tidak dapat dibaca: batalkan satu penggabungan dahulu.",
};

const refusal_ja: RefusalWords = {
  reasonRequired: "理由は必須です。",
  sameRecord: "記録を自分自身に統合することはできません。",
  drillAndReal: "訓練用の記録と実際の記録は、決して統合できません。",
  notMerged: "その記録は、現在この記録に統合されていません。",
  sourceAlreadyMerged:
    "統合しようとしている記録は、すでに {id} に統合されています。",
  targetAlreadyMerged:
    "残る側の記録自体がすでに {id} に統合されています。そちらに統合してください。",
  chainTooLong:
    "16 件を超える統合の連鎖になり、読み取れなくなります。先にいずれかの統合を取り消してください。",
};

const refusal_ko: RefusalWords = {
  reasonRequired: "사유는 필수입니다.",
  sameRecord: "기록을 자기 자신에 병합할 수 없습니다.",
  drillAndReal: "훈련 기록과 실제 기록은 절대 병합할 수 없습니다.",
  notMerged: "그 기록은 현재 이 기록에 병합되어 있지 않습니다.",
  sourceAlreadyMerged: "병합하려는 기록은 이미 {id}에 병합되어 있습니다.",
  targetAlreadyMerged:
    "남기려는 기록 자체가 이미 {id}에 병합되어 있습니다. 그쪽에 병합하십시오.",
  chainTooLong:
    "16개를 넘는 병합 연결이 되어 읽을 수 없게 됩니다. 먼저 병합 하나를 취소하세요.",
};

const refusal_sw: RefusalWords = {
  reasonRequired: "Sababu inahitajika.",
  sameRecord: "Rekodi haiwezi kuunganishwa na yenyewe.",
  drillAndReal:
    "Rekodi ya mazoezi na rekodi halisi haziwezi kuunganishwa kamwe.",
  notMerged: "Rekodi hiyo haijaunganishwa na hii kwa sasa.",
  sourceAlreadyMerged:
    "Rekodi unayotaka kuunganisha tayari imeunganishwa na {id}.",
  targetAlreadyMerged:
    "Rekodi unayotaka kubaki nayo tayari imeunganishwa na {id}. Unganisha na hiyo.",
  chainTooLong:
    "Hii ingeunda mnyororo wa miunganisho zaidi ya 16 usioweza kusomwa: tengua muunganisho mmoja kwanza.",
};

const refusal_sv: RefusalWords = {
  reasonRequired: "En orsak krävs.",
  sameRecord: "En journal kan inte slås samman med sig själv.",
  drillAndReal:
    "En övningsjournal och en verklig journal kan aldrig slås samman.",
  notMerged: "Den journalen är inte sammanslagen med den här just nu.",
  sourceAlreadyMerged:
    "Journalen du vill slå samman är redan sammanslagen med {id}.",
  targetAlreadyMerged:
    "Journalen du vill behålla är redan sammanslagen med {id}. Slå samman med den i stället.",
  chainTooLong:
    "Det skulle ge en kedja med mer än 16 sammanslagningar, som inte kan läsas: ångra först en sammanslagning.",
};

const refusal_nl: RefusalWords = {
  reasonRequired: "Een reden is verplicht.",
  sameRecord: "Een dossier kan niet met zichzelf worden samengevoegd.",
  drillAndReal:
    "Een oefendossier en een echt dossier kunnen nooit worden samengevoegd.",
  notMerged: "Dat dossier is op dit moment niet met dit dossier samengevoegd.",
  sourceAlreadyMerged:
    "Het dossier dat u wilt samenvoegen, is al samengevoegd met {id}.",
  targetAlreadyMerged:
    "Het dossier dat u wilt behouden, is al samengevoegd met {id}. Voeg in plaats daarvan met dat dossier samen.",
  chainTooLong:
    "Dit zou een keten van meer dan 16 samenvoegingen geven, die niet gelezen kan worden: maak eerst een samenvoeging ongedaan.",
};

const refusal_vi: RefusalWords = {
  reasonRequired: "Bắt buộc phải có lý do.",
  sameRecord: "Không thể gộp một hồ sơ vào chính nó.",
  drillAndReal:
    "Không bao giờ có thể gộp một hồ sơ diễn tập với một hồ sơ thật.",
  notMerged: "Hồ sơ đó hiện không được gộp vào hồ sơ này.",
  sourceAlreadyMerged: "Hồ sơ quý vị muốn gộp đi đã được gộp vào {id}.",
  targetAlreadyMerged:
    "Hồ sơ quý vị muốn giữ lại đã được gộp vào {id}. Hãy gộp vào hồ sơ đó thay thế.",
  chainTooLong:
    "Thao tác này tạo ra chuỗi hơn 16 lần gộp, không thể đọc được: hãy hoàn tác một lần gộp trước.",
};

const refusal_pt: RefusalWords = {
  reasonRequired: "É obrigatório informar um motivo.",
  sameRecord: "Um registro não pode ser unido a si mesmo.",
  drillAndReal:
    "Um registro de simulação nunca pode ser unido a um registro real.",
  notMerged: "Esse registro não está unido a este neste momento.",
  sourceAlreadyMerged: "O registro que você quer unir já foi unido a {id}.",
  targetAlreadyMerged:
    "O registro que você quer manter já foi unido a {id}. Una a esse registro.",
  chainTooLong:
    "Isto criaria uma cadeia de mais de 16 fusões, que não poderia ser lida: anule primeiro uma fusão.",
};

const refusal_zh: RefusalWords = {
  reasonRequired: "必须填写原因。",
  sameRecord: "记录不能与自身合并。",
  drillAndReal: "演练记录与真实记录永远不能合并。",
  notMerged: "该记录当前没有合并到此记录中。",
  sourceAlreadyMerged: "要并入的记录已合并到 {id}。",
  targetAlreadyMerged: "保留的记录本身已合并到 {id}:请合并到那一条。",
  chainTooLong: "这将形成超过 16 次合并的链条，无法读取：请先撤销一次合并。",
};

const refusal_zhtw: RefusalWords = {
  reasonRequired: "必須填寫原因。",
  sameRecord: "記錄不能與自身合併。",
  drillAndReal: "演練記錄與真實記錄永遠不能合併。",
  notMerged: "該記錄當前沒有合併到此記錄中。",
  sourceAlreadyMerged: "要併入的記錄已合併到 {id}。",
  targetAlreadyMerged: "保留的記錄本身已合併到 {id}:請合併到那一條。",
  chainTooLong: "這將形成超過 16 次合併的鏈條，無法讀取：請先復原一次合併。",
};

const refusal_hi: RefusalWords = {
  reasonRequired: "कारण आवश्यक है।",
  sameRecord: "कोई रिकॉर्ड स्वयं में मर्ज नहीं किया जा सकता।",
  drillAndReal: "अभ्यास रिकॉर्ड और वास्तविक रिकॉर्ड को कभी मर्ज नहीं किया जा सकता।",
  notMerged: "वह रिकॉर्ड अभी इस रिकॉर्ड में मर्ज नहीं है।",
  sourceAlreadyMerged:
    "जिस रिकॉर्ड को मर्ज करना था, वह पहले ही {id} में मर्ज हो चुका है।",
  targetAlreadyMerged: "बचा हुआ रिकॉर्ड स्वयं {id} में मर्ज हो चुका है: उसी में मर्ज करें।",
  chainTooLong:
    "इससे 16 से अधिक विलयों की शृंखला बनेगी, जिसे पढ़ा नहीं जा सकेगा: पहले कोई एक विलय पूर्ववत करें।",
};

const refusal_ar: RefusalWords = {
  reasonRequired: "السبب مطلوب.",
  sameRecord: "لا يمكن دمج سجل مع نفسه.",
  drillAndReal: "لا يمكن أبدًا دمج سجل تدريبي مع سجل حقيقي.",
  notMerged: "هذا السجل غير مدمج حاليًا في هذا السجل.",
  sourceAlreadyMerged: "السجل المراد دمجه سبق دمجه في {id}.",
  targetAlreadyMerged: "السجل المتبقي نفسه مدمج في {id}: ادمج في ذلك السجل.",
  chainTooLong:
    "سينتج عن ذلك سلسلة من أكثر من 16 عملية دمج لا يمكن قراءتها: تراجع عن إحدى عمليات الدمج أولاً.",
};

const refusal_cy: RefusalWords = {
  reasonRequired: "Mae angen rheswm.",
  sameRecord: "Ni ellir uno cofnod ag ef ei hun.",
  drillAndReal: "Ni ellir byth uno cofnod ymarfer â chofnod go iawn.",
  notMerged: "Nid yw'r cofnod hwnnw wedi'i uno â'r un hwn ar hyn o bryd.",
  sourceAlreadyMerged: "Roedd y cofnod i'w uno eisoes wedi'i uno â {id}.",
  targetAlreadyMerged:
    "Roedd y cofnod sy'n aros wedi'i uno ag {id}: unwch â'r un hwnnw.",
  chainTooLong:
    "Byddai hynny'n creu cadwyn o fwy nag 16 uniad na ellid ei darllen: dadwnewch uniad yn gyntaf.",
};

const refusal_da: RefusalWords = {
  reasonRequired: "En begrundelse er påkrævet.",
  sameRecord: "En journal kan ikke slås sammen med sig selv.",
  drillAndReal:
    "En øvelsesjournal og en rigtig journal kan aldrig slås sammen.",
  notMerged: "Den journal er ikke slået sammen med denne lige nu.",
  sourceAlreadyMerged:
    "Den journal, du vil slå sammen, er allerede slået sammen med {id}.",
  targetAlreadyMerged:
    "Den journal, du vil beholde, er allerede slået sammen med {id}. Slå i stedet sammen med den.",
  chainTooLong:
    "Det ville give en kæde med mere end 16 sammenlægninger, som ikke kan læses: fortryd først en sammenlægning.",
};

const refusal_it: RefusalWords = {
  reasonRequired: "È richiesto un motivo.",
  sameRecord: "Una cartella non può essere unita a se stessa.",
  drillAndReal:
    "Una cartella di esercitazione e una cartella reale non possono mai essere unite.",
  notMerged: "Quella cartella non è unita a questa in questo momento.",
  sourceAlreadyMerged: "La cartella che vuoi unire è già stata unita a {id}.",
  targetAlreadyMerged:
    "La cartella che vuoi mantenere è già stata unita a {id}. Unisci invece a quella.",
  chainTooLong:
    "Si creerebbe una catena di oltre 16 unioni, che non si potrebbe leggere: annulli prima un'unione.",
};

const refusal_ur: RefusalWords = {
  reasonRequired: "وجہ دینا ضروری ہے۔",
  sameRecord: "کسی ریکارڈ کو اپنے آپ میں ضم نہیں کیا جا سکتا۔",
  drillAndReal: "مشق کے ریکارڈ کو کبھی حقیقی ریکارڈ میں ضم نہیں کیا جا سکتا۔",
  notMerged: "وہ ریکارڈ ابھی اس میں ضم نہیں ہے۔",
  sourceAlreadyMerged:
    "جس ریکارڈ کو آپ ضم کرنا چاہتے ہیں وہ پہلے ہی {id} میں ضم ہو چکا ہے۔",
  targetAlreadyMerged:
    "جس ریکارڈ کو آپ رکھنا چاہتے ہیں وہ پہلے ہی {id} میں ضم ہو چکا ہے۔ اس ریکارڈ میں ضم کریں۔",
  chainTooLong:
    "اس سے 16 سے زیادہ انضمام کی زنجیر بن جائے گی جو پڑھی نہیں جا سکے گی: پہلے کوئی ایک انضمام واپس کریں۔",
};

export const REFUSAL_WORDS: Partial<Record<Locale, RefusalWords>> = {
  "ar-001": refusal_ar,
  "ar-dz": refusal_ar,
  "ar-eg": refusal_ar,
  "cy-001": refusal_cy,
  "cy-ar": refusal_cy,
  "cy-gb": refusal_cy,
  "de-001": refusal_de,
  "de-de": refusal_de,
  "de-at": refusal_de,
  "es-001": refusal_es,
  "es-es": refusal_es,
  "es-mx": refusal_es,
  "fr-001": refusal_fr,
  "fr-ca": refusal_fr,
  "fr-fr": refusal_fr,
  "hi-001": refusal_hi,
  "hi-in": refusal_hi,
  "hi-np": refusal_hi,
  "id-001": refusal_id,
  "id-id": refusal_id,
  "id-my": refusal_id,
  "ja-001": refusal_ja,
  "ja-jp": refusal_ja,
  "ko-001": refusal_ko,
  "ko-kr": refusal_ko,
  "sw-001": refusal_sw,
  "sw-tz": refusal_sw,
  "sv-001": refusal_sv,
  "sv-se": refusal_sv,
  "nl-001": refusal_nl,
  "nl-nl": refusal_nl,
  "pt-001": refusal_pt,
  "pt-br": refusal_pt,
  "pt-pt": refusal_pt,
  "ur-001": refusal_ur,
  "da-001": refusal_da,
  "it-001": refusal_it,
  "it-it": refusal_it,
  "vi-001": refusal_vi,
  "vi-vn": refusal_vi,
  "bn-001": refusal_bn,
  "bn-bd": refusal_bn,
  "bn-in": refusal_bn,
  "ru-001": refusal_ru,
  "ru-by": refusal_ru,
  "ru-ru": refusal_ru,
  "zh-001": refusal_zh,
  "zh-cn": refusal_zh,
  "zh-tw": refusal_zhtw,
};

/** The refusal words for `locale`, English where there is no translation. */
export function refusalWords(locale: Locale): RefusalWords {
  return (
    REFUSAL_WORDS[locale] ??
    REFUSAL_WORDS[baseLocale(locale)] ??
    REFUSAL_ENGLISH
  );
}

/** The reasons a patient record is refused (CQ-38, 422 `error_codes`). Machine-written, not reviewed. */
export type PatientProblemWords = Record<
  | "familyNameRequired"
  | "birthDateInvalid"
  | "birthDateInFuture"
  | "nationalNumberPlaceholder"
  | "nationalNumberCheckDigit"
  | "identifierIncomplete"
  | "temporaryIdentityReasonRequired",
  string
>;

const problem_de: PatientProblemWords = {
  familyNameRequired: "Mindestens ein Name mit Familiennamen ist erforderlich.",
  birthDateInvalid:
    "Das Geburtsdatum muss ein Jahr, ein Jahr mit Monat oder ein echtes Datum sein.",
  birthDateInFuture: "Das Geburtsdatum darf nicht in der Zukunft liegen.",
  nationalNumberPlaceholder:
    "Die nationale Gesundheitsnummer ist ein Platzhalter (zehnmal dieselbe Ziffer), keine vergebene Nummer.",
  nationalNumberCheckDigit:
    "Die nationale Gesundheitsnummer besteht die Prüfziffernprüfung nicht.",
  identifierIncomplete: "Eine Kennung braucht ein System und einen Wert.",
  temporaryIdentityReasonRequired:
    "Dies ist eine vorläufige Identität: Für eine echte Identität ist eine Begründung erforderlich.",
};

const problem_es: PatientProblemWords = {
  familyNameRequired: "Se requiere al menos un nombre con apellido.",
  birthDateInvalid:
    "La fecha de nacimiento debe ser un año, un año y mes, o una fecha real.",
  birthDateInFuture: "La fecha de nacimiento no puede estar en el futuro.",
  nationalNumberPlaceholder:
    "El número sanitario nacional es un marcador (diez copias de un mismo dígito), no un número asignado.",
  nationalNumberCheckDigit:
    "El número sanitario nacional no supera la comprobación del dígito de control.",
  identifierIncomplete: "Un identificador necesita un sistema y un valor.",
  temporaryIdentityReasonRequired:
    "Esta es una identidad temporal: para asignar una identidad real se necesita un motivo.",
};

const problem_fr: PatientProblemWords = {
  familyNameRequired: "Au moins un nom avec un nom de famille est obligatoire.",
  birthDateInvalid:
    "La date de naissance doit être une année, une année et un mois, ou une date réelle.",
  birthDateInFuture: "La date de naissance ne peut pas être dans le futur.",
  nationalNumberPlaceholder:
    "Le numéro de santé national est un numéro factice (dix fois le même chiffre), pas un numéro attribué.",
  nationalNumberCheckDigit:
    "Le numéro de santé national échoue au contrôle de la clé.",
  identifierIncomplete: "Un identifiant a besoin d'un système et d'une valeur.",
  temporaryIdentityReasonRequired:
    "Ceci est une identité temporaire : un motif est obligatoire pour attribuer une identité réelle.",
};

const problem_ru: PatientProblemWords = {
  familyNameRequired: "Нужно хотя бы одно имя с фамилией.",
  birthDateInvalid:
    "Дата рождения должна быть годом, годом и месяцем или настоящей датой.",
  birthDateInFuture: "Дата рождения не может быть в будущем.",
  nationalNumberPlaceholder:
    "Национальный номер медицинского страхования — условный номер (одна и та же цифра десять раз), а не присвоенный.",
  nationalNumberCheckDigit:
    "Национальный номер медицинского страхования не прошёл проверку контрольной цифры.",
  identifierIncomplete: "Для идентификатора нужны система и значение.",
  temporaryIdentityReasonRequired:
    "Это временная идентификация: чтобы присвоить настоящую, нужна причина.",
};

const problem_bn: PatientProblemWords = {
  familyNameRequired: "পদবিসহ অন্তত একটি নাম দরকার।",
  birthDateInvalid:
    "জন্মতারিখ একটি বছর, বছর ও মাস, অথবা একটি প্রকৃত তারিখ হতে হবে।",
  birthDateInFuture: "জন্মতারিখ ভবিষ্যতের হতে পারে না।",
  nationalNumberPlaceholder:
    "জাতীয় স্বাস্থ্য নম্বরটি একটি স্থানধারক (একই অঙ্ক দশবার), প্রদত্ত নম্বর নয়।",
  nationalNumberCheckDigit:
    "জাতীয় স্বাস্থ্য নম্বর যাচাই অঙ্কের পরীক্ষায় উত্তীর্ণ হয়নি।",
  identifierIncomplete: "শনাক্তকারীর জন্য একটি ব্যবস্থা ও একটি মান দরকার।",
  temporaryIdentityReasonRequired:
    "এটি একটি অস্থায়ী পরিচয়: প্রকৃত পরিচয় দিতে একটি কারণ দরকার।",
};

const problem_id: PatientProblemWords = {
  familyNameRequired: "Setidaknya satu nama dengan nama keluarga diperlukan.",
  birthDateInvalid:
    "Tanggal lahir harus berupa tahun, tahun dan bulan, atau tanggal yang sebenarnya.",
  birthDateInFuture: "Tanggal lahir tidak boleh di masa depan.",
  nationalNumberPlaceholder:
    "Nomor kesehatan nasional adalah nomor pengganti (angka yang sama sepuluh kali), bukan nomor yang diberikan.",
  nationalNumberCheckDigit:
    "Nomor kesehatan nasional tidak lolos pemeriksaan digit pemeriksa.",
  identifierIncomplete: "Pengenal memerlukan sebuah sistem dan sebuah nilai.",
  temporaryIdentityReasonRequired:
    "Ini identitas sementara: memberikan identitas sebenarnya memerlukan alasan.",
};

const problem_ja: PatientProblemWords = {
  familyNameRequired: "姓のある名前が、少なくとも 1 つ必要です。",
  birthDateInvalid:
    "生年月日は、実在する年、年と月、または日付でなければなりません。",
  birthDateInFuture: "生年月日を未来の日付にすることはできません。",
  nationalNumberPlaceholder:
    "国民健康番号が仮の番号（同じ数字の 10 回の繰り返し）で、付与された番号ではありません。",
  nationalNumberCheckDigit:
    "国民健康番号がチェックディジットの検査に通りません。",
  identifierIncomplete: "識別子には、システムと値が必要です。",
  temporaryIdentityReasonRequired:
    "これは仮の身元です。本当の身元を入力するには、理由が必要です。",
};

const problem_ko: PatientProblemWords = {
  familyNameRequired: "성이 있는 이름이 하나 이상 필요합니다.",
  birthDateInvalid:
    "생년월일은 실제로 존재하는 연도, 연월 또는 날짜여야 합니다.",
  birthDateInFuture: "생년월일은 미래일 수 없습니다.",
  nationalNumberPlaceholder:
    "국민건강번호가 임시 번호(같은 숫자 10개 반복)이며 부여된 번호가 아닙니다.",
  nationalNumberCheckDigit:
    "국민건강번호가 검사 숫자 확인을 통과하지 못합니다.",
  identifierIncomplete: "식별자에는 시스템과 값이 필요합니다.",
  temporaryIdentityReasonRequired:
    "임시 신원입니다. 실제 신원을 입력하려면 사유가 필요합니다.",
};

const problem_sw: PatientProblemWords = {
  familyNameRequired: "Angalau jina moja lenye jina la ukoo linahitajika.",
  birthDateInvalid:
    "Tarehe ya kuzaliwa lazima iwe mwaka, mwaka na mwezi, au tarehe halisi.",
  birthDateInFuture: "Tarehe ya kuzaliwa haiwezi kuwa ya wakati ujao.",
  nationalNumberPlaceholder:
    "Nambari ya taifa ya afya ni kishikilia nafasi (tarakimu ile ile mara kumi), si nambari iliyotolewa.",
  nationalNumberCheckDigit:
    "Nambari ya taifa ya afya haipiti ukaguzi wa tarakimu ya kuthibitisha.",
  identifierIncomplete: "Kitambulisho kinahitaji mfumo na thamani.",
  temporaryIdentityReasonRequired:
    "Huu ni utambulisho wa muda. Sababu inahitajika ili kuweka utambulisho halisi.",
};

const problem_sv: PatientProblemWords = {
  familyNameRequired: "Minst ett namn med ett efternamn krävs.",
  birthDateInvalid:
    "Födelsedatumet måste vara ett år, ett år och en månad, eller ett verkligt datum.",
  birthDateInFuture: "Födelsedatumet får inte ligga i framtiden.",
  nationalNumberPlaceholder:
    "Det nationella hälsonumret är en platshållare (samma siffra tio gånger), inte ett utfärdat nummer.",
  nationalNumberCheckDigit:
    "Det nationella hälsonumret klarar inte kontrollsiffran.",
  identifierIncomplete: "En identifierare behöver ett system och ett värde.",
  temporaryIdentityReasonRequired:
    "Det här är en tillfällig identitet. En orsak krävs för att ange en verklig identitet.",
};

const problem_nl: PatientProblemWords = {
  familyNameRequired: "Ten minste één naam met een achternaam is verplicht.",
  birthDateInvalid:
    "De geboortedatum moet een jaar, een jaar en maand, of een echte datum zijn.",
  birthDateInFuture: "De geboortedatum kan niet in de toekomst liggen.",
  nationalNumberPlaceholder:
    "Het nationale gezondheidsnummer is een plaatsvervanger (hetzelfde cijfer tien keer), geen uitgegeven nummer.",
  nationalNumberCheckDigit:
    "Het nationale gezondheidsnummer doorstaat de controlecijfercontrole niet.",
  identifierIncomplete:
    "Een identificatie heeft een systeem en een waarde nodig.",
  temporaryIdentityReasonRequired:
    "Dit is een tijdelijke identiteit. Een reden is verplicht om een echte identiteit in te voeren.",
};

const problem_vi: PatientProblemWords = {
  familyNameRequired: "Bắt buộc có ít nhất một tên kèm họ.",
  birthDateInvalid:
    "Ngày sinh phải là một năm, một năm và tháng, hoặc một ngày có thật.",
  birthDateInFuture: "Ngày sinh không được ở trong tương lai.",
  nationalNumberPlaceholder:
    "Mã số y tế quốc gia là một giá trị giữ chỗ (cùng một chữ số lặp mười lần), không phải một số đã được cấp.",
  nationalNumberCheckDigit:
    "Mã số y tế quốc gia không qua được kiểm tra chữ số kiểm soát.",
  identifierIncomplete: "Một mã định danh cần có một hệ thống và một giá trị.",
  temporaryIdentityReasonRequired:
    "Đây là một danh tính tạm thời. Bắt buộc phải có lý do để nhập danh tính thật.",
};

const problem_pt: PatientProblemWords = {
  familyNameRequired: "É obrigatório pelo menos um nome com sobrenome.",
  birthDateInvalid:
    "A data de nascimento deve ser um ano, um ano e mês, ou uma data real.",
  birthDateInFuture: "A data de nascimento não pode estar no futuro.",
  nationalNumberPlaceholder:
    "O número nacional de saúde é um valor provisório (o mesmo dígito repetido dez vezes), não um número emitido.",
  nationalNumberCheckDigit:
    "O número nacional de saúde não passa na verificação do dígito de controle.",
  identifierIncomplete: "Um identificador precisa de um sistema e de um valor.",
  temporaryIdentityReasonRequired:
    "Esta é uma identidade temporária. É obrigatório informar um motivo para inserir a identidade real.",
};

const problem_zh: PatientProblemWords = {
  familyNameRequired: "至少需要一个带姓氏的姓名。",
  birthDateInvalid: "出生日期必须是年份、年月或真实日期。",
  birthDateInFuture: "出生日期不能是未来的日期。",
  nationalNumberPlaceholder:
    "国家健康号码是占位符(同一数字重复十次),不是已签发的号码。",
  nationalNumberCheckDigit: "国家健康号码未通过校验位检查。",
  identifierIncomplete: "标识符需要系统和值。",
  temporaryIdentityReasonRequired:
    "这是临时身份：更改为真实身份时需要说明原因。",
};

const problem_zhtw: PatientProblemWords = {
  familyNameRequired: "至少需要一個帶姓氏的姓名。",
  birthDateInvalid: "出生日期必須是年份、年月或真實日期。",
  birthDateInFuture: "出生日期不能是未來的日期。",
  nationalNumberPlaceholder:
    "國家健康號碼是佔位符(同一數字重複十次),不是已簽發的號碼。",
  nationalNumberCheckDigit: "國家健康號碼未透過校驗位檢查。",
  identifierIncomplete: "識別符號需要系統和值。",
  temporaryIdentityReasonRequired:
    "這是臨時身份：更改為真實身份時需要說明原因。",
};

const problem_hi: PatientProblemWords = {
  familyNameRequired: "कम से कम एक नाम, उपनाम के साथ, आवश्यक है।",
  birthDateInvalid:
    "जन्म तिथि एक वर्ष, वर्ष और महीना, या वास्तविक तिथि होनी चाहिए।",
  birthDateInFuture: "जन्म तिथि भविष्य की नहीं हो सकती।",
  nationalNumberPlaceholder:
    "राष्ट्रीय स्वास्थ्य नंबर एक प्लेसहोल्डर है (एक ही अंक दस बार), जारी किया गया नंबर नहीं।",
  nationalNumberCheckDigit: "राष्ट्रीय स्वास्थ्य नंबर चेक-डिजिट जाँच में विफल है।",
  identifierIncomplete: "पहचानकर्ता के लिए सिस्टम और मान दोनों आवश्यक हैं।",
  temporaryIdentityReasonRequired:
    "यह अस्थायी पहचान है: वास्तविक पहचान देने के लिए कारण आवश्यक है।",
};

const problem_ar: PatientProblemWords = {
  familyNameRequired: "مطلوب اسم واحد على الأقل مع اسم العائلة.",
  birthDateInvalid:
    "يجب أن يكون تاريخ الميلاد سنة، أو سنة وشهرًا، أو تاريخًا حقيقيًا.",
  birthDateInFuture: "لا يمكن أن يكون تاريخ الميلاد في المستقبل.",
  nationalNumberPlaceholder:
    "رقم الصحة الوطني عنصر نائب (عشر نسخ من رقم واحد) وليس رقمًا صادرًا.",
  nationalNumberCheckDigit: "رقم الصحة الوطني لا يجتاز فحص رقم التحقق.",
  identifierIncomplete: "يحتاج المعرّف إلى نظام وقيمة.",
  temporaryIdentityReasonRequired:
    "هذه هوية مؤقتة: يلزم ذكر سبب لتعيين هوية حقيقية.",
};

const problem_cy: PatientProblemWords = {
  familyNameRequired: "Mae angen o leiaf un enw gydag enw teuluol.",
  birthDateInvalid:
    "Rhaid i'r dyddiad geni fod yn flwyddyn, yn flwyddyn a mis, neu'n ddyddiad go iawn.",
  birthDateInFuture: "Ni all y dyddiad geni fod yn y dyfodol.",
  nationalNumberPlaceholder:
    "Dim ond llanwr yw rhif iechyd cenedlaethol (deg copi o'r un digid), nid rhif a gyhoeddwyd.",
  nationalNumberCheckDigit:
    "Nid yw rhif iechyd cenedlaethol yn pasio'r prawf digid gwirio.",
  identifierIncomplete: "Mae angen system a gwerth ar ddynodydd.",
  temporaryIdentityReasonRequired:
    "Hunaniaeth dros dro yw hon: mae angen rheswm i roi hunaniaeth go iawn.",
};

const problem_da: PatientProblemWords = {
  familyNameRequired: "Mindst ét navn med et efternavn er påkrævet.",
  birthDateInvalid:
    "Fødselsdatoen skal være et år, et år og en måned, eller en rigtig dato.",
  birthDateInFuture: "Fødselsdatoen må ikke ligge i fremtiden.",
  nationalNumberPlaceholder:
    "Det nationale sundhedsnummer er en pladsholder (samme ciffer ti gange), ikke et udstedt nummer.",
  nationalNumberCheckDigit:
    "Det nationale sundhedsnummer består ikke kontrolcifferkontrollen.",
  identifierIncomplete: "En identifikator skal have et system og en værdi.",
  temporaryIdentityReasonRequired:
    "Dette er en midlertidig identitet. En begrundelse er påkrævet for at indtaste en rigtig identitet.",
};

const problem_it: PatientProblemWords = {
  familyNameRequired: "È richiesto almeno un nome con un cognome.",
  birthDateInvalid:
    "La data di nascita deve essere un anno, un anno e un mese, oppure una data reale.",
  birthDateInFuture: "La data di nascita non può essere nel futuro.",
  nationalNumberPlaceholder:
    "Il numero sanitario nazionale è un segnaposto (la stessa cifra dieci volte), non un numero rilasciato.",
  nationalNumberCheckDigit:
    "Il numero sanitario nazionale non supera il controllo della cifra di controllo.",
  identifierIncomplete: "Un identificativo deve avere un sistema e un valore.",
  temporaryIdentityReasonRequired:
    "Questa è un'identità temporanea. Per inserire un'identità reale è richiesto un motivo.",
};

const problem_ur: PatientProblemWords = {
  familyNameRequired: "کم از کم ایک نام خاندانی نام کے ساتھ ضروری ہے۔",
  birthDateInvalid:
    "تاریخ پیدائش سال، سال اور مہینہ، یا حقیقی تاریخ ہونی چاہیے۔",
  birthDateInFuture: "تاریخ پیدائش مستقبل کی نہیں ہو سکتی۔",
  nationalNumberPlaceholder:
    "قومی صحت نمبر عارضی جگہ پُر کرنے والی قدر ہے (ایک ہی ہندسہ دس بار)، جاری کیا گیا نمبر نہیں۔",
  nationalNumberCheckDigit: "قومی صحت نمبر چیک ڈیجٹ کی جانچ میں پاس نہیں ہوتا۔",
  identifierIncomplete: "ایک شناختی نشان کو نظام اور قدر دونوں چاہئیں۔",
  temporaryIdentityReasonRequired:
    "یہ ایک عارضی شناخت ہے۔ حقیقی شناخت درج کرنے کے لیے وجہ دینا ضروری ہے۔",
};

export const PATIENT_PROBLEM_WORDS: Partial<
  Record<Locale, PatientProblemWords>
> = {
  "ar-001": problem_ar,
  "ar-dz": problem_ar,
  "ar-eg": problem_ar,
  "cy-001": problem_cy,
  "cy-ar": problem_cy,
  "cy-gb": problem_cy,
  "de-001": problem_de,
  "de-de": problem_de,
  "de-at": problem_de,
  "es-001": problem_es,
  "es-es": problem_es,
  "es-mx": problem_es,
  "fr-001": problem_fr,
  "fr-ca": problem_fr,
  "fr-fr": problem_fr,
  "hi-001": problem_hi,
  "hi-in": problem_hi,
  "hi-np": problem_hi,
  "id-001": problem_id,
  "id-id": problem_id,
  "id-my": problem_id,
  "ja-001": problem_ja,
  "ja-jp": problem_ja,
  "ko-001": problem_ko,
  "ko-kr": problem_ko,
  "sw-001": problem_sw,
  "sw-tz": problem_sw,
  "sv-001": problem_sv,
  "sv-se": problem_sv,
  "nl-001": problem_nl,
  "nl-nl": problem_nl,
  "pt-001": problem_pt,
  "pt-br": problem_pt,
  "pt-pt": problem_pt,
  "ur-001": problem_ur,
  "da-001": problem_da,
  "it-001": problem_it,
  "it-it": problem_it,
  "vi-001": problem_vi,
  "vi-vn": problem_vi,
  "bn-001": problem_bn,
  "bn-bd": problem_bn,
  "bn-in": problem_bn,
  "ru-001": problem_ru,
  "ru-by": problem_ru,
  "ru-ru": problem_ru,
  "zh-001": problem_zh,
  "zh-cn": problem_zh,
  "zh-tw": problem_zhtw,
};

/** The patient-problem words for `locale`, or null where there is no translation (the API's English is shown). */
export function translatedPatientProblemWords(
  locale: Locale,
): PatientProblemWords | null {
  return (
    PATIENT_PROBLEM_WORDS[locale] ??
    PATIENT_PROBLEM_WORDS[baseLocale(locale)] ??
    null
  );
}
