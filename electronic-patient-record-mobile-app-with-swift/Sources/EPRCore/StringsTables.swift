// The app's words in 52 locales (WL-9), one table per language: `zh-tw` and `pt-pt` have their own, every other
// regional locale reads its language's table (`Locales.table`).
//
// MACHINE-WRITTEN on 2026-12-01. NOT REVIEWED by a speaker of any of these languages, nor by a clinician who speaks
// them. Translations are machine-written until a speaker reviews them; never call a table here reviewed. The sixteen
// keys shared with the web UI are copied from its tables (electronic-patient-record-ui-with-svelte/src/lib/strings.*.ts),
// so they carry the same wording and the same unreviewed status; `warningPrefix` and `sampleHeading` exist only here.
// `pt-pt` is the Brazilian table with the UI's `pt-pt` word swaps applied.

extension Strings {
    /// Chinese. Machine-written, not reviewed.
    static let zh001 = Strings(
        homeTitle: "电子病历",
        notClinical: "不可用于临床。请勿输入真实的患者数据。",
        warningPrefix: "重要",
        notAvailable: "不可用",
        bannerLabel: "患者横幅",
        bannerBorn: "出生",
        bannerNoBirthDate: "未记录出生日期",
        bannerNationalNumber: "国家健康号码",
        bannerOtherId: "其他标识符",
        bannerNone: "没有记录",
        bannerDrill: "演练——并非真实患者。此处记录的任何内容都不属于任何人。",
        bannerTemporaryIdentity: "临时身份——尚未确认身份。姓名和出生日期只是占位，并非此人本人的。",
        sampleHeading: "示例患者（合成数据）",
        signInRequired: "请登录后继续。",
        forbidden: "您的角色不允许此操作。",
        rateLimited: "刚才请求过多。此项未执行，也没有任何更改。请稍候再试。",
        searchNothing: "请至少输入一个搜索词。",
        noResults: "没有匹配的患者。",
        error: "请求失败。请勿认为操作已完成，也不要认为没有可显示的内容。"
    )

    /// Taiwanese Mandarin. Machine-written, not reviewed.
    static let zhTW = Strings(
        homeTitle: "電子病歷",
        notClinical: "不可用於臨床。請勿輸入真實的患者資料。",
        warningPrefix: "重要",
        notAvailable: "不可用",
        bannerLabel: "患者橫幅",
        bannerBorn: "出生",
        bannerNoBirthDate: "未記錄出生日期",
        bannerNationalNumber: "國家健康號碼",
        bannerOtherId: "其他識別符號",
        bannerNone: "沒有記錄",
        bannerDrill: "演練——並非真實患者。此處記錄的任何內容都不屬於任何人。",
        bannerTemporaryIdentity: "臨時身份——尚未確認身份。姓名和出生日期只是佔位，並非此人本人的。",
        sampleHeading: "範例病人（合成資料）",
        signInRequired: "請登入後繼續。",
        forbidden: "您的角色不允許此操作。",
        rateLimited: "剛才請求過多。此項未執行，也沒有任何更改。請稍候再試。",
        searchNothing: "請至少輸入一個搜尋詞。",
        noResults: "沒有匹配的患者。",
        error: "請求失敗。請勿認為操作已完成，也不要認為沒有可顯示的內容。"
    )

    /// Hindi. Machine-written, not reviewed.
    static let hi001 = Strings(
        homeTitle: "इलेक्ट्रॉनिक रोगी रिकॉर्ड",
        notClinical: "नैदानिक उपयोग के लिए नहीं। वास्तविक रोगी डेटा दर्ज न करें।",
        warningPrefix: "महत्वपूर्ण",
        notAvailable: "उपलब्ध नहीं",
        bannerLabel: "रोगी बैनर",
        bannerBorn: "जन्म",
        bannerNoBirthDate: "जन्म तिथि दर्ज नहीं",
        bannerNationalNumber: "राष्ट्रीय स्वास्थ्य संख्या",
        bannerOtherId: "अन्य पहचानकर्ता",
        bannerNone: "कोई दर्ज नहीं",
        bannerDrill: "अभ्यास — वास्तविक रोगी नहीं। यहाँ दर्ज कुछ भी किसी व्यक्ति का नहीं है।",
        bannerTemporaryIdentity: "अस्थायी पहचान — अभी पहचान नहीं हुई। नाम और जन्म तिथि स्थानापन्न हैं, इस व्यक्ति के अपने नहीं।",
        sampleHeading: "नमूना रोगी (कृत्रिम)",
        signInRequired: "जारी रखने के लिए साइन इन करें।",
        forbidden: "आपकी भूमिका इसकी अनुमति नहीं देती।",
        rateLimited: "अभी बहुत अधिक अनुरोध हुए हैं। यह अनुरोध पूरा नहीं किया गया और कुछ भी नहीं बदला। थोड़ी देर प्रतीक्षा करें और फिर प्रयास करें।",
        searchNothing: "कम से कम एक खोज शब्द दर्ज करें।",
        noResults: "कोई रोगी मेल नहीं खाता।",
        error: "अनुरोध विफल रहा। यह न मानें कि कार्य हो गया है, या दिखाने के लिए कुछ नहीं है।"
    )

    /// Welsh. Machine-written, not reviewed.
    static let cy001 = Strings(
        homeTitle: "Cofnod Electronig y Claf",
        notClinical: "Nid at ddefnydd clinigol. Peidiwch â rhoi data cleifion go iawn i mewn.",
        warningPrefix: "Pwysig",
        notAvailable: "dim ar gael",
        bannerLabel: "Baner y claf",
        bannerBorn: "Ganwyd",
        bannerNoBirthDate: "Dyddiad geni heb ei gofnodi",
        bannerNationalNumber: "Rhif iechyd cenedlaethol",
        bannerOtherId: "Dynodwr arall",
        bannerNone: "dim wedi'i gofnodi",
        bannerDrill: "YMARFER — NID CLAF GO IAWN. Nid yw dim a gofnodir yma yn perthyn i berson.",
        bannerTemporaryIdentity: "HUNANIAETH DROS DRO — HEB EI ADNABOD ETO. Mae'r enw a'r dyddiad geni yn ddalfannau, nid rhai'r person hwn ei hun.",
        sampleHeading: "Claf enghreifftiol (synthetig)",
        signInRequired: "Mewngofnodwch i barhau.",
        forbidden: "Nid yw eich rôl yn caniatáu hyn.",
        rateLimited: "Gormod o geisiadau ar hyn o bryd. Ni chafodd y cais hwn ei gyflawni ac ni newidiwyd dim. Arhoswch ennyd a rhowch gynnig arall arni.",
        searchNothing: "Rhowch o leiaf un term chwilio.",
        noResults: "Nid oes claf yn cyfateb.",
        error: "Methodd y cais. Peidiwch â chymryd yn ganiataol ei fod wedi’i wneud, nac nad oes dim i’w ddangos."
    )

    /// Arabic. Machine-written, not reviewed.
    static let ar001 = Strings(
        homeTitle: "السجل الإلكتروني للمريض",
        notClinical: "ليس للاستخدام السريري. لا تُدخل بيانات مرضى حقيقية.",
        warningPrefix: "مهم",
        notAvailable: "غير متاح",
        bannerLabel: "لافتة المريض",
        bannerBorn: "تاريخ الميلاد",
        bannerNoBirthDate: "تاريخ الميلاد غير مسجَّل",
        bannerNationalNumber: "الرقم الصحي الوطني",
        bannerOtherId: "معرّف آخر",
        bannerNone: "لا شيء مسجَّل",
        bannerDrill: "تدريب — ليس مريضاً حقيقياً. لا شيء مسجَّل هنا يخص شخصاً.",
        bannerTemporaryIdentity: "هوية مؤقتة — لم يُتعرَّف عليه بعد. الاسم وتاريخ الميلاد بدائل مؤقتة، وليسا لهذا الشخص.",
        sampleHeading: "مريض نموذجي (بيانات اصطناعية)",
        signInRequired: "سجّل الدخول للمتابعة.",
        forbidden: "دورك لا يسمح بهذا.",
        rateLimited: "طلبات كثيرة جداً الآن. لم يُنفَّذ هذا الطلب ولم يتغير شيء. انتظر قليلاً وحاول مرة أخرى.",
        searchNothing: "أدخل مصطلح بحث واحداً على الأقل.",
        noResults: "لا يوجد مريض مطابق.",
        error: "فشل الطلب. لا تفترضوا أنه قد تم، أو أنه لا يوجد ما يُعرض."
    )

    /// Spanish. Machine-written, not reviewed.
    static let es001 = Strings(
        homeTitle: "Historia clínica electrónica",
        notClinical: "No apto para uso clínico. No introduzca datos reales de pacientes.",
        warningPrefix: "Importante",
        notAvailable: "no disponible",
        bannerLabel: "Banner del paciente",
        bannerBorn: "Nacimiento",
        bannerNoBirthDate: "Fecha de nacimiento no registrada",
        bannerNationalNumber: "Número nacional de salud",
        bannerOtherId: "Otro identificador",
        bannerNone: "ninguno registrado",
        bannerDrill: "SIMULACRO — NO ES UN PACIENTE REAL. Nada de lo registrado aquí pertenece a una persona.",
        bannerTemporaryIdentity: "IDENTIDAD TEMPORAL — AÚN NO IDENTIFICADO. El nombre y la fecha de nacimiento son provisionales, no son los de esta persona.",
        sampleHeading: "Paciente de ejemplo (sintético)",
        signInRequired: "Inicie sesión para continuar.",
        forbidden: "Su rol no permite esto.",
        rateLimited: "Demasiadas solicitudes en este momento. Esta no se llevó a cabo y no se cambió nada. Espere un momento e inténtelo de nuevo.",
        searchNothing: "Introduzca al menos un término de búsqueda.",
        noResults: "Ningún paciente coincide.",
        error: "La solicitud falló. No dé por hecho que se realizó, ni que no hay nada que mostrar."
    )

    /// French. Machine-written, not reviewed.
    static let fr001 = Strings(
        homeTitle: "Dossier patient électronique",
        notClinical: "Ne pas utiliser en clinique. Ne saisissez pas de données réelles de patients.",
        warningPrefix: "Important",
        notAvailable: "non disponible",
        bannerLabel: "Bandeau du patient",
        bannerBorn: "Naissance",
        bannerNoBirthDate: "Date de naissance non enregistrée",
        bannerNationalNumber: "Numéro national de santé",
        bannerOtherId: "Autre identifiant",
        bannerNone: "aucun enregistré",
        bannerDrill: "EXERCICE — PAS UN VRAI PATIENT. Rien de ce qui est enregistré ici n'appartient à une personne.",
        bannerTemporaryIdentity: "IDENTITÉ PROVISOIRE — PAS ENCORE IDENTIFIÉ. Le nom et la date de naissance sont des valeurs de remplacement, pas ceux de cette personne.",
        sampleHeading: "Patient d'exemple (synthétique)",
        signInRequired: "Connectez-vous pour continuer.",
        forbidden: "Votre rôle ne le permet pas.",
        rateLimited: "Trop de requêtes en ce moment. Celle-ci n'a pas été exécutée et rien n'a été modifié. Patientez un instant et réessayez.",
        searchNothing: "Saisissez au moins un terme de recherche.",
        noResults: "Aucun patient ne correspond.",
        error: "La demande a échoué. Ne supposez pas qu’elle a été effectuée, ni qu’il n’y a rien à afficher."
    )

    /// Russian. Machine-written, not reviewed.
    static let ru001 = Strings(
        homeTitle: "Электронная медицинская карта",
        notClinical: "Не для клинического использования. Не вводите реальные данные пациентов.",
        warningPrefix: "Важно",
        notAvailable: "недоступно",
        bannerLabel: "Баннер пациента",
        bannerBorn: "Родился",
        bannerNoBirthDate: "Дата рождения не записана",
        bannerNationalNumber: "Национальный номер медицинского страхования",
        bannerOtherId: "Другой идентификатор",
        bannerNone: "не записано",
        bannerDrill: "УЧЕНИЯ — НЕ РЕАЛЬНЫЙ ПАЦИЕНТ. Ничто записанное здесь не принадлежит человеку.",
        bannerTemporaryIdentity: "ВРЕМЕННАЯ ИДЕНТИФИКАЦИЯ — ЛИЧНОСТЬ ЕЩЁ НЕ УСТАНОВЛЕНА. Имя и дата рождения — заполнители, а не данные самого человека.",
        sampleHeading: "Пример пациента (синтетические данные)",
        signInRequired: "Войдите, чтобы продолжить.",
        forbidden: "Ваша роль этого не позволяет.",
        rateLimited: "Слишком много запросов за короткое время. Этот запрос не выполнен, ничего не изменено. Подождите немного и повторите.",
        searchNothing: "Введите хотя бы один поисковый запрос.",
        noResults: "Подходящих пациентов нет.",
        error: "Запрос не выполнен. Не считайте, что действие выполнено или что показывать нечего."
    )

    /// Bengali. Machine-written, not reviewed.
    static let bn001 = Strings(
        homeTitle: "ইলেকট্রনিক রোগী নথি",
        notClinical: "ক্লিনিক্যাল ব্যবহারের জন্য নয়। প্রকৃত রোগীর তথ্য দেবেন না।",
        warningPrefix: "গুরুত্বপূর্ণ",
        notAvailable: "পাওয়া যায়নি",
        bannerLabel: "রোগীর ব্যানার",
        bannerBorn: "জন্ম",
        bannerNoBirthDate: "জন্মতারিখ নথিভুক্ত নেই",
        bannerNationalNumber: "জাতীয় স্বাস্থ্য নম্বর",
        bannerOtherId: "অন্য শনাক্তকারী",
        bannerNone: "কিছু নথিভুক্ত নেই",
        bannerDrill: "মহড়া — প্রকৃত রোগী নয়। এখানে নথিভুক্ত কিছুই কোনো ব্যক্তির নয়।",
        bannerTemporaryIdentity: "অস্থায়ী পরিচয় — এখনও শনাক্ত করা হয়নি। নাম ও জন্মতারিখ অস্থায়ী স্থানধারক, এই ব্যক্তির নিজের নয়।",
        sampleHeading: "নমুনা রোগী (কৃত্রিম)",
        signInRequired: "চালিয়ে যেতে সাইন-ইন করুন।",
        forbidden: "আপনার ভূমিকায় এটি অনুমোদিত নয়।",
        rateLimited: "এই মুহূর্তে অনেক বেশি অনুরোধ। এটি সম্পন্ন হয়নি এবং কিছুই বদলায়নি। একটু অপেক্ষা করে আবার চেষ্টা করুন।",
        searchNothing: "অন্তত একটি অনুসন্ধানের শব্দ দিন।",
        noResults: "কোনো রোগী মেলেনি।",
        error: "অনুরোধটি ব্যর্থ হয়েছে। কাজটি হয়ে গেছে, বা দেখানোর কিছু নেই, এমন ধরে নেবেন না।"
    )

    /// Indonesian. Machine-written, not reviewed.
    static let id001 = Strings(
        homeTitle: "Rekam Pasien Elektronik",
        notClinical: "Bukan untuk penggunaan klinis. Jangan memasukkan data pasien yang sebenarnya.",
        warningPrefix: "Penting",
        notAvailable: "tidak tersedia",
        bannerLabel: "Spanduk pasien",
        bannerBorn: "Lahir",
        bannerNoBirthDate: "Tanggal lahir tidak dicatat",
        bannerNationalNumber: "Nomor kesehatan nasional",
        bannerOtherId: "Pengenal lain",
        bannerNone: "tidak ada yang dicatat",
        bannerDrill: "LATIHAN — BUKAN PASIEN SUNGGUHAN. Tidak ada yang dicatat di sini milik seseorang.",
        bannerTemporaryIdentity: "IDENTITAS SEMENTARA — BELUM DIIDENTIFIKASI. Nama dan tanggal lahir hanyalah pengganti, bukan milik orang ini.",
        sampleHeading: "Pasien contoh (sintetis)",
        signInRequired: "Masuk untuk melanjutkan.",
        forbidden: "Peran Anda tidak mengizinkan hal ini.",
        rateLimited: "Terlalu banyak permintaan saat ini. Permintaan ini tidak dilaksanakan dan tidak ada yang diubah. Tunggu sebentar lalu coba lagi.",
        searchNothing: "Masukkan setidaknya satu kata pencarian.",
        noResults: "Tidak ada pasien yang cocok.",
        error: "Permintaan gagal. Jangan menganggap bahwa tindakan sudah dilakukan, atau bahwa tidak ada yang dapat ditampilkan."
    )

    /// Japanese. Machine-written, not reviewed.
    static let ja001 = Strings(
        homeTitle: "電子患者記録",
        notClinical: "臨床では使用しないでください。実際の患者データは入力しないでください。",
        warningPrefix: "重要",
        notAvailable: "利用不可",
        bannerLabel: "患者バナー",
        bannerBorn: "生年月日",
        bannerNoBirthDate: "生年月日は記録されていません",
        bannerNationalNumber: "国民健康番号",
        bannerOtherId: "その他の識別子",
        bannerNone: "記録なし",
        bannerDrill: "訓練用：実在の患者ではありません。ここに記録されたものは、誰のものでもありません。",
        bannerTemporaryIdentity: "仮の身元：身元はまだ特定されていません。氏名と生年月日は仮のもので、この方自身のものではありません。",
        sampleHeading: "サンプル患者（合成データ）",
        signInRequired: "続行するにはサインインしてください。",
        forbidden: "お客様の役割ではこの操作は許可されていません。",
        rateLimited: "ただいまリクエストが多すぎます。この操作は実行されておらず、何も変更されていません。しばらく待ってから、もう一度お試しください。",
        searchNothing: "検索語を少なくとも 1 つ入力してください。",
        noResults: "一致する患者はいません。",
        error: "リクエストに失敗しました。処理が完了した、または表示する内容がないと判断しないでください。"
    )

    /// Korean. Machine-written, not reviewed.
    static let ko001 = Strings(
        homeTitle: "전자 환자 기록",
        notClinical: "임상에 사용하지 마십시오. 실제 환자 데이터를 입력하지 마십시오.",
        warningPrefix: "중요",
        notAvailable: "사용할 수 없음",
        bannerLabel: "환자 배너",
        bannerBorn: "출생",
        bannerNoBirthDate: "생년월일이 기록되지 않음",
        bannerNationalNumber: "국민건강번호",
        bannerOtherId: "기타 식별자",
        bannerNone: "기록된 것 없음",
        bannerDrill: "훈련 — 실제 환자가 아닙니다. 여기에 기록된 내용은 어느 사람의 것도 아닙니다.",
        bannerTemporaryIdentity: "임시 신원 — 아직 신원 미확인. 이름과 생년월일은 이 사람 본인의 것이 아닌 임시 값입니다.",
        sampleHeading: "샘플 환자(합성 데이터)",
        signInRequired: "계속하려면 로그인하십시오.",
        forbidden: "회원님의 역할로는 이 작업을 할 수 없습니다.",
        rateLimited: "지금은 요청이 너무 많습니다. 이 요청은 수행되지 않았고 아무것도 변경되지 않았습니다. 잠시 기다린 후 다시 시도하십시오.",
        searchNothing: "검색어를 하나 이상 입력하십시오.",
        noResults: "일치하는 환자가 없습니다.",
        error: "요청에 실패했습니다. 처리가 완료되었거나 표시할 내용이 없다고 간주하지 마십시오."
    )

    /// Swahili. Machine-written, not reviewed.
    static let sw001 = Strings(
        homeTitle: "Rekodi ya Mgonjwa ya Kielektroniki",
        notClinical: "Haifai kwa matumizi ya kitabibu. Usiweke data halisi ya wagonjwa.",
        warningPrefix: "Muhimu",
        notAvailable: "haipatikani",
        bannerLabel: "Bango la mgonjwa",
        bannerBorn: "Alizaliwa",
        bannerNoBirthDate: "Tarehe ya kuzaliwa haijarekodiwa",
        bannerNationalNumber: "Nambari ya taifa ya afya",
        bannerOtherId: "Kitambulisho kingine",
        bannerNone: "hakuna kilichorekodiwa",
        bannerDrill: "MAZOEZI — SI MGONJWA HALISI. Hakuna kilichorekodiwa hapa kinachomhusu mtu.",
        bannerTemporaryIdentity: "UTAMBULISHO WA MUDA — BADO HAJATAMBULIWA. Jina na tarehe ya kuzaliwa ni vishikilia nafasi, si vya mtu huyu mwenyewe.",
        sampleHeading: "Mgonjwa wa mfano (wa kubuni)",
        signInRequired: "Ingia ili kuendelea.",
        forbidden: "Jukumu lako haliruhusu hili.",
        rateLimited: "Maombi ni mengi mno kwa sasa. Hili halikutekelezwa na hakuna kilichobadilishwa. Subiri kidogo kisha ujaribu tena.",
        searchNothing: "Weka angalau neno moja la kutafuta.",
        noResults: "Hakuna mgonjwa anayelingana.",
        error: "Ombi limeshindikana. Usichukulie kwamba limefanyika, au kwamba hakuna cha kuonyesha."
    )

    /// Swedish. Machine-written, not reviewed.
    static let sv001 = Strings(
        homeTitle: "Elektronisk patientjournal",
        notClinical: "Inte för klinisk användning. Ange inga verkliga patientuppgifter.",
        warningPrefix: "Viktigt",
        notAvailable: "inte tillgänglig",
        bannerLabel: "Patientbanderoll",
        bannerBorn: "Född",
        bannerNoBirthDate: "Födelsedatum inte registrerat",
        bannerNationalNumber: "Nationellt hälsonummer",
        bannerOtherId: "Annan identifierare",
        bannerNone: "inga registrerade",
        bannerDrill: "ÖVNING — INTE EN VERKLIG PATIENT. Inget som registreras här tillhör en person.",
        bannerTemporaryIdentity: "TILLFÄLLIG IDENTITET — INTE IDENTIFIERAD ÄNNU. Namnet och födelsedatumet är platshållare, inte den här personens egna.",
        sampleHeading: "Exempelpatient (syntetisk)",
        signInRequired: "Logga in för att fortsätta.",
        forbidden: "Din roll tillåter inte detta.",
        rateLimited: "För många förfrågningar just nu. Den här genomfördes inte och ingenting ändrades. Vänta en stund och försök igen.",
        searchNothing: "Ange minst en sökterm.",
        noResults: "Ingen patient matchar.",
        error: "Begäran misslyckades. Utgå inte från att den har utförts eller att det inte finns något att visa."
    )

    /// Dutch. Machine-written, not reviewed.
    static let nl001 = Strings(
        homeTitle: "Elektronisch patiëntendossier",
        notClinical: "Niet voor klinisch gebruik. Voer geen echte patiëntgegevens in.",
        warningPrefix: "Belangrijk",
        notAvailable: "niet beschikbaar",
        bannerLabel: "Patiëntbanner",
        bannerBorn: "Geboren",
        bannerNoBirthDate: "Geboortedatum niet vastgelegd",
        bannerNationalNumber: "Nationaal gezondheidsnummer",
        bannerOtherId: "Overige identificatie",
        bannerNone: "geen vastgelegd",
        bannerDrill: "OEFENING — GEEN ECHTE PATIËNT. Niets wat hier is vastgelegd, hoort bij een persoon.",
        bannerTemporaryIdentity: "TIJDELIJKE IDENTITEIT — NOG NIET GEÏDENTIFICEERD. De naam en geboortedatum zijn plaatsvervangers, niet die van deze persoon zelf.",
        sampleHeading: "Voorbeeldpatiënt (synthetisch)",
        signInRequired: "Log in om door te gaan.",
        forbidden: "Uw rol staat dit niet toe.",
        rateLimited: "Op dit moment te veel verzoeken. Dit verzoek is niet uitgevoerd en er is niets gewijzigd. Wacht even en probeer het opnieuw.",
        searchNothing: "Voer ten minste één zoekterm in.",
        noResults: "Geen enkele patiënt komt overeen.",
        error: "Het verzoek is mislukt. Ga er niet van uit dat het is uitgevoerd, of dat er niets te tonen is."
    )

    /// Vietnamese. Machine-written, not reviewed.
    static let vi001 = Strings(
        homeTitle: "Hồ sơ bệnh án điện tử",
        notClinical: "Không dùng trong lâm sàng. Đừng nhập dữ liệu bệnh nhân thật.",
        warningPrefix: "Quan trọng",
        notAvailable: "không có",
        bannerLabel: "Biểu ngữ bệnh nhân",
        bannerBorn: "Sinh",
        bannerNoBirthDate: "Chưa ghi nhận ngày sinh",
        bannerNationalNumber: "Mã số y tế quốc gia",
        bannerOtherId: "Mã định danh khác",
        bannerNone: "chưa ghi nhận",
        bannerDrill: "DIỄN TẬP — KHÔNG PHẢI BỆNH NHÂN THẬT. Không có gì ghi ở đây thuộc về một người.",
        bannerTemporaryIdentity: "DANH TÍNH TẠM THỜI — CHƯA XÁC ĐỊNH ĐƯỢC. Tên và ngày sinh là chỗ giữ chỗ, không phải của chính người này.",
        sampleHeading: "Bệnh nhân mẫu (dữ liệu giả lập)",
        signInRequired: "Hãy đăng nhập để tiếp tục.",
        forbidden: "Vai trò của quý vị không cho phép việc này.",
        rateLimited: "Hiện có quá nhiều yêu cầu. Yêu cầu này chưa được thực hiện và không có gì thay đổi. Hãy chờ một lát rồi thử lại.",
        searchNothing: "Hãy nhập ít nhất một từ khóa tìm kiếm.",
        noResults: "Không có bệnh nhân nào khớp.",
        error: "Yêu cầu không thành công. Xin đừng cho rằng thao tác đã được thực hiện, hoặc không có gì để hiển thị."
    )

    /// German. Machine-written, not reviewed.
    static let de001 = Strings(
        homeTitle: "Elektronische Patientenakte",
        notClinical: "Nicht für den klinischen Einsatz. Geben Sie keine echten Patientendaten ein.",
        warningPrefix: "Wichtig",
        notAvailable: "nicht verfügbar",
        bannerLabel: "Patientenbanner",
        bannerBorn: "Geboren",
        bannerNoBirthDate: "Geburtsdatum nicht erfasst",
        bannerNationalNumber: "Nationale Gesundheitsnummer",
        bannerOtherId: "Andere Kennung",
        bannerNone: "keine erfasst",
        bannerDrill: "ÜBUNG — KEINE ECHTE PATIENTIN, KEIN ECHTER PATIENT. Nichts, was hier erfasst ist, gehört zu einer Person.",
        bannerTemporaryIdentity: "VORLÄUFIGE IDENTITÄT — NOCH NICHT IDENTIFIZIERT. Name und Geburtsdatum sind Platzhalter, nicht die eigenen dieser Person.",
        sampleHeading: "Beispielpatient (synthetisch)",
        signInRequired: "Melden Sie sich an, um fortzufahren.",
        forbidden: "Ihre Rolle erlaubt dies nicht.",
        rateLimited: "Gerade zu viele Anfragen. Diese wurde nicht ausgeführt, und nichts wurde geändert. Warten Sie einen Moment und versuchen Sie es erneut.",
        searchNothing: "Geben Sie mindestens einen Suchbegriff ein.",
        noResults: "Keine Patientin und kein Patient passt.",
        error: "Die Anfrage ist fehlgeschlagen. Gehen Sie nicht davon aus, dass sie ausgeführt wurde oder dass es nichts anzuzeigen gibt."
    )

    /// Brazilian Portuguese. Machine-written, not reviewed.
    static let pt001 = Strings(
        homeTitle: "Registro Eletrônico do Paciente",
        notClinical: "Não é para uso clínico. Não introduza dados reais de pacientes.",
        warningPrefix: "Importante",
        notAvailable: "indisponível",
        bannerLabel: "Faixa do paciente",
        bannerBorn: "Nascimento",
        bannerNoBirthDate: "Data de nascimento não registrada",
        bannerNationalNumber: "Número nacional de saúde",
        bannerOtherId: "Outro identificador",
        bannerNone: "nenhum registrado",
        bannerDrill: "SIMULAÇÃO — NÃO É UM PACIENTE REAL. Nada registrado aqui pertence a uma pessoa.",
        bannerTemporaryIdentity: "IDENTIDADE TEMPORÁRIA — AINDA NÃO IDENTIFICADO. O nome e a data de nascimento são provisórios, não são os da própria pessoa.",
        sampleHeading: "Paciente de exemplo (sintético)",
        signInRequired: "Entre para continuar.",
        forbidden: "O seu papel não permite isto.",
        rateLimited: "Pedidos demais neste momento. Este não foi executado e nada foi alterado. Aguarde um instante e tente novamente.",
        searchNothing: "Insira pelo menos um termo de pesquisa.",
        noResults: "Nenhum paciente encontrado.",
        error: "A solicitação falhou. Não presuma que ela foi concluída nem que não há nada a mostrar."
    )

    /// European Portuguese. Machine-written, not reviewed.
    static let ptPT = Strings(
        homeTitle: "Registo Eletrónico do Paciente",
        notClinical: "Não é para uso clínico. Não introduza dados reais de pacientes.",
        warningPrefix: "Importante",
        notAvailable: "indisponível",
        bannerLabel: "Faixa do paciente",
        bannerBorn: "Nascimento",
        bannerNoBirthDate: "Data de nascimento não registada",
        bannerNationalNumber: "Número nacional de saúde",
        bannerOtherId: "Outro identificador",
        bannerNone: "nenhum registado",
        bannerDrill: "SIMULAÇÃO — NÃO É UM PACIENTE REAL. Nada registado aqui pertence a uma pessoa.",
        bannerTemporaryIdentity: "IDENTIDADE TEMPORÁRIA — AINDA NÃO IDENTIFICADO. O nome e a data de nascimento são provisórios, não são os da própria pessoa.",
        sampleHeading: "Paciente de exemplo (sintético)",
        signInRequired: "Inicie sessão para continuar.",
        forbidden: "O seu papel não permite isto.",
        rateLimited: "Pedidos demais neste momento. Este não foi executado e nada foi alterado. Aguarde um instante e tente novamente.",
        searchNothing: "Introduza pelo menos um termo de pesquisa.",
        noResults: "Nenhum paciente encontrado.",
        error: "O pedido falhou. Não presuma que foi concluído nem que não há nada a mostrar."
    )

    /// Urdu. Machine-written, not reviewed.
    static let ur001 = Strings(
        homeTitle: "الیکٹرانک مریض ریکارڈ",
        notClinical: "طبی استعمال کے لیے نہیں۔ مریضوں کا اصل ڈیٹا درج نہ کریں۔",
        warningPrefix: "اہم",
        notAvailable: "دستیاب نہیں",
        bannerLabel: "مریض کا بینر",
        bannerBorn: "پیدائش",
        bannerNoBirthDate: "تاریخ پیدائش درج نہیں",
        bannerNationalNumber: "قومی صحت نمبر",
        bannerOtherId: "دوسرا شناختی نشان",
        bannerNone: "کوئی درج نہیں",
        bannerDrill: "مشق — حقیقی مریض نہیں۔ یہاں درج کچھ بھی کسی شخص کا نہیں ہے۔",
        bannerTemporaryIdentity: "عارضی شناخت — ابھی شناخت نہیں ہوئی۔ نام اور تاریخ پیدائش عارضی جگہ پُر کرنے والے ہیں، اس شخص کے اپنے نہیں۔",
        sampleHeading: "نمونہ مریض (مصنوعی)",
        signInRequired: "جاری رکھنے کے لیے سائن اِن کریں۔",
        forbidden: "آپ کا کردار اس کی اجازت نہیں دیتا۔",
        rateLimited: "ابھی بہت زیادہ درخواستیں آئیں۔ یہ درخواست پوری نہیں کی گئی اور کچھ تبدیل نہیں ہوا۔ ذرا انتظار کریں اور دوبارہ کوشش کریں۔",
        searchNothing: "کم از کم ایک تلاش کا لفظ درج کریں۔",
        noResults: "کوئی مریض مطابقت نہیں رکھتا۔",
        error: "درخواست ناکام ہو گئی۔ یہ نہ سمجھیں کہ کام ہو گیا ہے، یا دکھانے کے لیے کچھ نہیں ہے۔"
    )

    /// Danish. Machine-written, not reviewed.
    static let da001 = Strings(
        homeTitle: "Elektronisk patientjournal",
        notClinical: "Ikke til klinisk brug. Indtast ikke rigtige patientdata.",
        warningPrefix: "Vigtigt",
        notAvailable: "ikke tilgængelig",
        bannerLabel: "Patientbanner",
        bannerBorn: "Født",
        bannerNoBirthDate: "Fødselsdato ikke registreret",
        bannerNationalNumber: "Nationalt sundhedsnummer",
        bannerOtherId: "Anden identifikator",
        bannerNone: "ingen registreret",
        bannerDrill: "ØVELSE — IKKE EN RIGTIG PATIENT. Intet, der registreres her, tilhører en person.",
        bannerTemporaryIdentity: "MIDLERTIDIG IDENTITET — ENDNU IKKE IDENTIFICERET. Navnet og fødselsdatoen er pladsholdere, ikke personens egne.",
        sampleHeading: "Eksempelpatient (syntetisk)",
        signInRequired: "Log ind for at fortsætte.",
        forbidden: "Din rolle tillader ikke dette.",
        rateLimited: "For mange forespørgsler lige nu. Denne blev ikke udført, og intet blev ændret. Vent et øjeblik, og prøv igen.",
        searchNothing: "Indtast mindst ét søgeord.",
        noResults: "Ingen patient matcher.",
        error: "Anmodningen mislykkedes. Gå ikke ud fra, at den er udført, eller at der ikke er noget at vise."
    )

    /// Italian. Machine-written, not reviewed.
    static let it001 = Strings(
        homeTitle: "Cartella clinica elettronica",
        notClinical: "Non per uso clinico. Non inserire dati reali di pazienti.",
        warningPrefix: "Importante",
        notAvailable: "non disponibile",
        bannerLabel: "Banner del paziente",
        bannerBorn: "Nato",
        bannerNoBirthDate: "Data di nascita non registrata",
        bannerNationalNumber: "Numero sanitario nazionale",
        bannerOtherId: "Altro identificativo",
        bannerNone: "nessuno registrato",
        bannerDrill: "ESERCITAZIONE — NON È UN PAZIENTE REALE. Nulla di ciò che è registrato qui appartiene a una persona.",
        bannerTemporaryIdentity: "IDENTITÀ TEMPORANEA — NON ANCORA IDENTIFICATO. Il nome e la data di nascita sono segnaposto, non quelli di questa persona.",
        sampleHeading: "Paziente di esempio (sintetico)",
        signInRequired: "Accedi per continuare.",
        forbidden: "Il tuo ruolo non lo consente.",
        rateLimited: "Troppe richieste in questo momento. Questa non è stata eseguita e nulla è stato modificato. Attendi un attimo e riprova.",
        searchNothing: "Inserisci almeno un termine di ricerca.",
        noResults: "Nessun paziente corrisponde.",
        error: "La richiesta non è riuscita. Non presuma che sia stata eseguita, né che non ci sia nulla da mostrare."
    )
}
