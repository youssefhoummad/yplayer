//! yPlayerRTL: the same program with an Arabic interface laid out right to left.
//!
//! Two things live here and nothing else does. `rtl()` says whether this build is the RTL variant, and `tr()` is the
//! one place a drawn English string passes through on its way to the screen. In the normal build `tr()` hands the
//! string straight back and `rtl()` is false, so that build is untouched by this module's existence - the compiler
//! folds both away. In the `rtl` build `tr()` looks the string up in the table below and falls back to the English
//! when a line is missing, so a screen that has not been translated yet reads as English rather than as a blank or a
//! key.
//!
//! The Arabic here is ours: the reference is English-only and has no Arabic anywhere, so there is nothing to copy for
//! the words themselves. The direction is a different matter - Qt mirrors a QML layout by itself under an RTL locale,
//! so a mirrored layout is what the reference would produce; this build reimplements that behaviour rather than
//! designing a new one.

/// True while the interface reads right to left.
///
/// This was a compile-time constant while there were two builds; it is a setting now (Settings → General →
/// Interface language), so it is read from a flag every drawing call asks. `DEFAULT_LANG` is what the build starts
/// with: Arabic in the yPlayerRTL build, English in the normal one.
static RTL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(cfg!(feature = "rtl"));

/// The language this build starts in, before anyone changes it.
pub const DEFAULT_LANG: &str = if cfg!(feature = "rtl") { "ar" } else { "en" };

pub fn rtl() -> bool {
    RTL.load(std::sync::atomic::Ordering::Relaxed)
}

/// Switch the interface's language, and with it its direction. Everything that draws asks `rtl()` per frame, so the
/// switch is live: the next frame is laid out the other way round.
pub fn set_lang(code: &str) {
    RTL.store(code == "ar", std::sync::atomic::Ordering::Relaxed);
}

pub fn lang() -> &'static str {
    if rtl() { "ar" } else { "en" }
}

/// Whether the Add-ons page draws in Arabic and right to left yet.
///
/// Main's order (23 Dec): the page's Arabic is written and its table entries are in place, but its cards still lay
/// their text under the button, so the page ships as it is today until that column is fixed and framed. One switch,
/// read by every translated line and by the page's own direction.
pub const ADDONS_PORTED: bool = true;

/// The name in the title bar and on the About page.
// her decision, 2026-12-25: the program is yPlayer in both builds - the Arabic one is not a second name. The
// reference's own window title is "yPlayer", and the name in the interface is the program's, so it is not translated.
pub const APP_NAME: &str = "yPlayer";

/// English → Arabic. Only lines that are drawn go in here; a missing line shows its English.
const AR: &[(&str, &str)] = &[
    // the idle player's cat (PixelCat.qml `.cat-say`)
    ("Meow!", "مياو!"),
    // the rail (Rail.qml)
    ("Home", "الرئيسية"),
    ("Videos", "الفيديوهات"),
    ("Music", "الموسيقى"),
    ("Audio", "الصوت"),
    ("Network", "الشبكة"),
    ("TV channels", "قنوات التلفاز"),
    ("Playlists", "قوائم التشغيل"),
    ("Recent", "الأخيرة"),
    ("Add item", "إضافة عنصر"),
    // the window's own words
    ("Settings", "الإعدادات"),
    ("Search", "بحث"),
    ("{} items", "{} عناصر"),
    ("1 item", "عنصر واحد"),
    ("2 items", "عنصران"),
    ("Continue watching", "متابعة المشاهدة"),
    ("Recently added", "أُضيف حديثًا"),
    // The strings she read and accepted, 25 December 2026 («ممتاز»): the list in strings-msa-draft.md, the
    // words exactly as she saw them. Drafted because the table had no Arabic for any of them, so each one was
    // drawn in English in the Arabic build until now.
    ("All channels", "كل القنوات"),
    ("Resolution", "الدقة"),
    ("Size (MB)", "الحجم (ميغابايت)"),
    ("Frame rate", "معدل الإطارات"),
    ("Show cover", "إظهار الغلاف"),
    ("Add to playlist", "إضافة إلى قائمة التشغيل"),
    ("Playlist exported", "تم تصدير قائمة التشغيل"),
    ("Could not write the playlist", "تعذر كتابة قائمة التشغيل"),
    ("Snapshot saved", "تم حفظ اللقطة"),
    ("Snapshot failed", "فشل حفظ اللقطة"),
    ("Stop converting?", "إيقاف التحويل؟"),
    ("Rename this list", "إعادة تسمية هذه القائمة"),
    ("Rename", "إعادة تسمية"),
    ("Delete playlist?", "حذف قائمة التشغيل؟"),
    ("Sharp upscaling on", "رفع الدقة الحاد مُفعّل"),
    ("Sharp upscaling off", "رفع الدقة الحاد مُعطّل"),
    ("Copy link", "نسخ الرابط"),
    ("Add a channel list…", "إضافة قائمة قنوات…"),
    ("Find lists in Extensions…", "البحث عن القوائم في الإضافات…"),
    ("Show logos", "إظهار الشعارات"),
    ("Load this list again", "إعادة تحميل هذه القائمة"),
    ("Rename this list…", "إعادة تسمية هذه القائمة…"),
    ("Remove this list", "إزالة هذه القائمة"),
    ("Mark as unwatched", "وسم كغير مُشاهد"),
    ("e.g. Favorite TV channels", "مثال: قنوات تلفزيون مفضلة"),
    ("File or URL, e.g. an audio track or dub", "ملف أو رابط، مثل مسار صوتي أو دبلجة"),
    ("e.g. Favorite songs", "مثال: أغانٍ مفضلة"),
    ("Drag files here or click to choose them", "اسحب الملفات إلى هنا أو انقر لاختيارها"),
    ("Click to choose more files", "انقر لاختيار ملفات أخرى"),
    ("Show more options", "إظهار خيارات أكثر"),
    ("Show fewer options", "إظهار خيارات أقل"),
    ("No subtitles found. Try a shorter title or another language.", "لم يتم العثور على ترجمات. جرّب عنوانًا أقصر أو لغة أخرى."),
    ("Title, e.g. The Show S01E05", "العنوان، مثل The Show S01E05"),
    ("Fits this file", "مطابق لهذا الملف"),
    ("Downloading…", "جارٍ التنزيل…"),
    ("Paste", "لصق"),
    ("Call the music section \"Audio\"", "تسمية قسم الموسيقى \"الصوت\""),
    ("Converting {} to {}", "جارٍ تحويل {} إلى {}"),
    ("Saving the sound of {} as {}", "حفظ صوت {} بصيغة {}"),
    ("Done — converted to {} ({size})", "تم — حُوِّل إلى {} ({size})"),
];


/// The settings window's own words: the pages and their titles, the three group headings, every section
/// heading and every row label. The reference is English-only, so the Arabic here is ours; the page list and the
/// order of the rows are the reference's own (SettingsWindow.qml `cats`, the pages under pages/).
const AR_SETTINGS: &[(&str, &str)] = &[
    ("Choose your language", "اختر لغتك"),
    ("You can change this later in Settings.", "يمكنك تغيير هذا لاحقًا في الإعدادات."),
    ("Welcome to Vela Player!", "مرحبًا بك في yPlayer!"),
    ("Vela Player is a free and open source media player that plays most video and audio files, as well as network streams and subtitles.", "yPlayer مشغّل وسائط حر ومفتوح المصدر، يشغّل معظم ملفات الفيديو والصوت، وكذلك بثّ الشبكة والترجمات."),
    ("Choose a media folder to get started with", "اختر مجلد وسائط للبدء"),
    ("Use the built-in SoundFont", "استعمل SoundFont المدمج"),
    ("Use built-in", "استعمل المدمج"),
    ("Built-in (FluidR3 Mono)", "المدمج (FluidR3 Mono)"),
    ("No folder – add one later in Settings", "بلا مجلد — أضِفه لاحقًا في الإعدادات"),
    ("Skip for now", "تخطَّ الآن"),
    ("Choose media folder", "اختر مجلد الوسائط"),
    ("Select your preferred theme and color.", "اختر المظهر واللون المفضّلين."),
    ("Make yPlayer your default player", "اجعل yPlayer مشغّلك الافتراضي"),
    ("Then videos and music open in yPlayer when you double-click them. You can also do this later in Settings → General.", "فتُفتح الفيديوهات والموسيقى في yPlayer عند النقر عليها مرتين. يمكنك فعل هذا لاحقًا أيضًا في الإعدادات ← عام."),
    ("Set as default player", "اجعله المشغّل الافتراضي"),
    ("Learn the basic keyboard shortcuts.", "تعلّم اختصارات لوحة المفاتيح الأساسية."),
    ("Find the full list in the menu (F1).", "القائمة الكاملة في قائمة التطبيق (F1)."),
    ("Continue", "متابعة"),
    ("Back", "رجوع"),
    ("Finish", "إنهاء"),
    ("Play / pause", "تشغيل / إيقاف مؤقت"),
    ("Fullscreen", "ملء الشاشة"),
    ("Seek backward / forward", "تقديم / تأخير"),
    ("Volume up / down", "رفع / خفض الصوت"),
    ("Previous / next", "السابق / التالي"),
    ("Show / hide queue", "إظهار / إخفاء القائمة"),
    ("Previous / next frame", "الإطار السابق / التالي"),
    ("Show / hide library", "إظهار / إخفاء المكتبة"),
    ("Cycle subtitle track", "تبديل مسار الترجمة"),
    ("Snapshot", "لقطة"),
    ("Cycle audio track", "تبديل المسار الصوتي"),
    ("Record", "تسجيل"),
    ("Version %1", "الإصدار %1"),
    ("No limit", "بلا حد"),
    ("This extension needs yPlayer %1 or newer", "هذه الإضافة تحتاج yPlayer %1 أو أحدث"),
    ("Theme %1: %2 is not a colour", "المظهر %1: %2 ليس لونًا"),
    ("Theme %1: the accent is not a colour", "المظهر %1: لون التمييز ليس لونًا"),
    ("A SoundFont file is missing: %1", "ملف SoundFont ناقص: %1"),
    ("A font file is missing: %1", "ملف الخط ناقص: %1"),
    ("%1 subtitles found", "تم إيجاد %1 ترجمة"),
    ("File not found", "الملف غير موجود"),
    ("Not a yPlayer extension (.velaext)", "ليست إضافة yPlayer (.velaext)"),
    ("The extension holds a file outside its folder", "الإضافة تحتوي على ملف خارج مجلدها"),
    ("The extension is too big", "الإضافة كبيرة جدًا"),
    ("Could not write the extension", "تعذّر كتابة الإضافة"),
    ("Not a yPlayer extension: extension.json is missing", "ليست إضافة yPlayer: ملف extension.json ناقص"),
    ("extension.json is not valid JSON", "ملف extension.json ليس JSON صحيحًا"),
    ("Could not install the extension", "تعذّر تثبيت الإضافة"),
    ("The extension has no valid id", "الإضافة ليس لها معرّف صحيح"),
    ("The extension has no name", "الإضافة ليس لها اسم"),
    ("The extension adds nothing yPlayer knows", "الإضافة لا تضيف شيئًا يعرفه yPlayer"),
    ("A theme has no name", "المظهر ليس له اسم"),
    ("A theme's base must be dark, light or black", "أساس المظهر يجب أن يكون داكنًا أو فاتحًا أو أسود"),
    ("A station needs a name and an http(s) address", "المحطة تحتاج اسمًا وعنوان http(s)"),
    ("A channel list needs a name and an http(s) address", "قائمة القنوات تحتاج اسمًا وعنوان http(s)"),
    ("%1 installed", "تم تثبيت %1"),
    ("%1 updated to %2", "تم تحديث %1 إلى %2"),
    ("Black is pure black (AMOLED): easier on the eyes in the dark and saves battery on OLED screens.", "الأسود أسود خالص \u{2066}(AMOLED)\u{2069}: أكثر راحة للعين في الظلام ويوفّر البطارية على شاشات OLED."),
    ("Colour themes that extensions add (Settings → Extensions). Choosing one of the themes above goes back to yPlayer's own.", "مظاهر الألوان التي تضيفها الإضافات (الإعدادات ← الإضافات). اختيار أحد المظاهر أعلاه يعيدك إلى مظاهر yPlayer نفسها."),
    ("The library page the app opens on.", "صفحة المكتبة التي يفتحها التطبيق عند البدء."),
    ("Ask for confirmation before deleting or clearing.", "يسأل للتأكيد قبل الحذف أو المسح."),
    ("Write ffmpeg and playback messages to a file.", "يكتب رسائل ffmpeg والتشغيل في ملف."),
    ("Off: the title bar and the taskbar only say yPlayer.", "عند التعطيل: يظهر yPlayer في شريط العنوان وشريط المهام فقط."),
    ("Shows \"Movie Name (2023)\" or \"S01E02 Episode Title\" instead of the file name with dots, website names and tags like 1080p or WEB-DL. Names you set yourself stay.", "يعرض «اسم الفيلم (2023)» أو «S01E02 عنوان الحلقة» بدل اسم الملف بنقاطه وأسماء المواقع ووسوم مثل 1080p أو WEB-DL. الأسماء التي تضبطها بنفسك تبقى."),
    ("As last time: the size, place and maximised or not, as you left it.", "كما في المرة السابقة: الحجم والموضع وحالة التكبير، كما تركتها."),
    ("Next to the window buttons while a video plays.", "بجانب أزرار النافذة أثناء تشغيل فيديو."),
    ("Windows 11 rounds window corners automatically.", "Windows 11 يستدير زوايا النوافذ تلقائيًا."),
    ("Gives videos and music the full width. The sidebar button (Q) brings it back.", "يمنح الفيديو والموسيقى العرض الكامل. زر الشريط الجانبي \u{2066}(Q)\u{2069} يعيده."),
    ("The video moves aside for the queue. Off: the queue lies over the video.", "ينتقل الفيديو جانبًا لقائمة الانتظار. عند التعطيل: القائمة تعلو الفيديو."),
    ("Matches the window to the video's shape when a new video starts, up to 70% of the screen, and again after you resize it (no black bars).", "يضبط النافذة على شكل الفيديو عند بدء فيديو جديد، حتى 70% من الشاشة، ومرة أخرى بعد تغيير حجمها، بلا أشرطة سوداء."),
    ("Shows how loud a song is across its length, so you can find its parts.", "يعرض مدى علو الأغنية على طولها، لتجد أجزاءها."),
    ("The whole title with the length, size and date, after the mouse rests on a file in the library.", "العنوان كاملًا مع المدة والحجم والتاريخ، بعد أن تستقر الفأرة على ملف في المكتبة."),
    ("Blur and gradient use the colors of the album cover.", "التمويه والتدرّج يستخدمان ألوان غلاف الألبوم."),
    ("Go to the previous or next file, or skip back and forward in what plays. P and N still go to the previous and next file.", "تنتقل إلى الملف السابق أو التالي، أو ترجع وتتقدّم في ما يُشغَّل. المفتاحان P وN ما زالا ينتقلان إلى الملف السابق والتالي."),
    ("How far the buttons beside play skip back and forward.", "مقدار الرجوع والتقدّم لأزرار بجانب التشغيل."),
    ("The quality of the picture next to the length, such as 480p SD or 1080p Full HD. For streams it changes when the stream changes quality.", "جودة الصورة بجانب المدة، مثل 480p SD أو 1080p Full HD. أما البثوث فتتغير عندما تتغير جودتها."),
    ("When off, the cursor stays visible in fullscreen; only the controls hide.", "عند التعطيل يبقى المؤشر ظاهرًا في ملء الشاشة، وتُخفى عناصر التحكم فقط."),
    ("When off, nothing you played is kept after a restart: no recent list, no watched marks and no files you only opened.", "عند التعطيل لا يُحفظ شيء مما شغّلته بعد إعادة التشغيل: لا قائمة أخيرة ولا علامات مشاهدة ولا ملفات فتحتها فقط."),
    ("With another choice than the menu, the menu is still under ⋯ in the title bar.", "مع اختيار آخر غير القائمة، تبقى القائمة تحت ⋯ في شريط العنوان."),
    ("System default", "افتراضي النظام"),
    ("Normal", "عادي"),
    ("Unchanged", "بلا تغيير"),
    ("Sign in", "تسجيل الدخول"),
    ("Separate from the subtitle size above. Lyrics shown as subtitles use the subtitle size.", "منفصل عن حجم الترجمة أعلاه. الكلمات المعروضة كترجمة تستخدم حجم الترجمة."),
    ("Loads .srt/.ass files with the same name as the video.", "يحمّل ملفات .srt و.ass التي تحمل اسم الفيديو نفسه."),
    ("For subtitle files that aren't saved as UTF-8 (often older Spanish, French, Russian or Arabic subtitles): Automatic uses UTF-8 when the file is, else your system's own. Choose another when letters come out wrong.", "لملفات الترجمة غير المحفوظة بترميز UTF-8 (غالبًا ترجمات قديمة بالإسبانية أو الفرنسية أو الروسية أو العربية): «تلقائي» يستخدم UTF-8 إن كان الملف به، وإلا ترميز نظامك. اختر غيره عندما تظهر الحروف خاطئة."),
    ("Embedded subtitles in this language are selected automatically.", "تُختار الترجمة المدمجة بهذه اللغة تلقائيًا."),
    ("Your own fonts, followed by every font installed on this computer.", "خطوطك أنت، ثم كل خط مثبت على هذا الحاسب."),
    ("A dark shadow behind the letters. Set the background opacity to 0% for subtitles without a box.", "ظل داكن خلف الحروف. اجعل عتامة الخلفية 0% لترجمة بلا صندوق."),
    ("The language that is spoken. Detecting it takes a moment at the start.", "اللغة التي تُنطق. كشفها يستغرق لحظة في البداية."),
    ("Whisper writes the subtitles in English, whatever language is spoken.", "يكتب Whisper الترجمة بالإنجليزية، أيًّا كانت اللغة المنطوقة."),
    ("From slow (−10) to fast (10).", "من بطيء (−10) إلى سريع (10)."),
    ("How loud the film itself stays while a line is read.", "مدى علو صوت الفيلم نفسه أثناء قراءة سطر."),
    ("Loads a .lrc file with the same name as the song, also when subtitles are not loaded automatically.", "يحمّل ملف .lrc يحمل اسم الأغنية نفسه، حتى عندما لا تُحمَّل الترجمة تلقائيًا."),
    ("Shows the lyrics large, following the song. Off: lyrics appear as subtitles. For videos, .lrc files are always shown as subtitles.", "يعرض الكلمات بحجم كبير تتبع الأغنية. عند التعطيل تظهر الكلمات كترجمة. أما الفيديو فتُعرض له ملفات .lrc دائمًا كترجمة."),
    ("No colour picker: the accent colour is read from settings.json.", "لا يوجد منتقي ألوان: لون التمييز يُقرأ من settings.json."),
    ("No file-association writer: this port does not register itself.", "لا كاتب ارتباطات ملفات: هذا المنفذ لا يسجّل نفسه."),
    ("No updater: this port is built and shipped by hand.", "لا يوجد محدّث: هذا المنفذ يُبنى ويُسلَّم يدويًا."),
    ("No welcome screen: this port has no onboarding.", "لا شاشة ترحيب: هذا المنفذ بلا تهيئة أولى."),
    ("No ffmpeg log: this port writes its own log (log.rs).", "لا سجل ffmpeg: هذا المنفذ يكتب سجله الخاص \u{2066}(log.rs)\u{2069}."),
    ("No key engine: keys.rs handles the reference's default keys and nothing rebinds them.", "لا محرك مفاتيح: keys.rs يتولى مفاتيح المرجع الافتراضية ولا شيء يعيد ربطها."),
    ("No mouse engine: the player takes the reference's fixed click and wheel actions.", "لا محرك فأرة: المشغل يستخدم نقرات المرجع وعجله الثابتة."),
    ("Sharp upscaling needs the reference's videofx shader; the port's video filter chain does not carry it.", "رفع الدقة الحاد يحتاج تظليل videofx من المرجع، وسلسلة مرشحات الفيديو في المنفذ لا تحمله."),
    ("Resetting the port's video filter chain is not wired to a row yet.", "إعادة ضبط سلسلة مرشحات الفيديو في المنفذ غير موصولة بصف بعد."),
    ("No crop, rotate, zoom or mirror: the picture is shown as it comes.", "لا قص ولا تدوير ولا تكبير ولا انعكاس: الصورة تُعرض كما تأتي."),
    ("Not applied: VLC's `gain` filter is not set by this port. The compressor, spatial audio and stereo widening are, in the player's quick settings.", "غير مطبَّق: مرشح gain في VLC لا يضبطه هذا المنفذ. الصوت المحيطي وتوسيع الستيريو يعملان، والضاغط كذلك، في الإعدادات السريعة للمشغل."),
    ("No audio-output choice: the libVLC output is left at its default.", "لا اختيار لمخرج الصوت: مخرج libVLC يُترك على افتراضيه."),
    ("This build reads .srt files saved as UTF-8; other character sets come with the next subtitle stage.", "هذا البناء يقرأ ملفات .srt المحفوظة بترميز UTF-8، والترميزات الأخرى تأتي في مرحلة الترجمة التالية."),
    ("No delay engine: libVLC's audio and subtitle delays are not set by this port.", "لا محرك تأخير: تأخير الصوت والترجمة في libVLC لا يضبطهما هذا المنفذ."),
    ("No font engine and no colour picker: this port draws subtitles with one built-in font, and reads subColor/subOutline from settings.json.", "لا محرك خطوط ولا منتقي ألوان: هذا المنفذ يرسم الترجمة بخط واحد مدمج، ويقرأ subColor وsubOutline من settings.json."),
    ("No Whisper engine: live subtitles are not ported.", "لا محرك Whisper: الترجمة المباشرة غير منقولة."),
    ("No voice engine on this system: there are no voices to choose, so reading aloud stays off.", "لا محرك نطق على هذا النظام: لا توجد أصوات للاختيار، لذلك تبقى القراءة بصوت عالٍ متوقفة."),
    ("No OpenSubtitles client: online subtitles are not ported.", "لا عميل OpenSubtitles: الترجمة عبر الإنترنت غير منقولة."),
    ("The lyrics view draws at one size: there is no size setting behind this row yet.", "عرض الكلمات يرسم بمقاس واحد: لا يوجد إعداد للمقاس خلف هذا الصف بعد."),
    ("No yt-dlp: links to video sites are not resolved by this port.", "لا yt-dlp: روابط مواقع الفيديو لا يحلّها هذا المنفذ."),
    ("No URL dialog: this port plays files and folders only.", "لا نافذة عنوان: هذا المنفذ يشغّل الملفات والمجلدات فقط."),
    ("No extension engine: .velaext themes, fonts, SoundFonts and stations are not ported.", "لا محرك إضافات: مظاهر .velaext والخطوط وSoundFonts والمحطات غير منقولة."),
    ("No decoder choice: the hardware-decoding option is not passed to libVLC.", "لا اختيار مفكك ترميز: خيار فك الترميز بالعتاد لا يُمرَّر إلى libVLC."),
    ("Windows' own per-app graphics preference (Settings → System → Display → Graphics) is written by the reference into the registry for yPlayer's own exe; this port does not write it, so the choice would not reach Windows.", "تفضيل الرسوميات لكل تطبيق في Windows (الإعدادات ← النظام ← العرض ← الرسوميات) يكتبه المرجع، وهذا المنفذ لا يكتبه."),
    ("The reference declares recAudio and reads it nowhere, so the switch changes nothing there and nothing here.", "المرجع يعلن recAudio ولا يقرأه في أي موضع، فالمفتاح لا يغيّر شيئًا هناك ولا هنا."),
    ("No snapshot: libVLC's snapshot is not wired in this port.", "لا لقطة: لقطة libVLC غير موصولة في هذا المنفذ."),
    ("No browser opener: this port opens files and folders only.", "لا فاتح متصفح: هذا المنفذ يفتح الملفات والمجلدات فقط."),
    ("The compressor, spatial audio and stereo widening work in the player's quick settings (Audio tab). This page does not draw its own rows for them yet.", "الصوت المحيطي وتوسيع الستيريو يعملان، والضاغط كذلك، في الإعدادات السريعة للمشغل (تبويب الصوت)، وهذه الصفحة ترسم المرشحات فقط."),
    ("Adding a font file is not in this port yet. The subtitle font is chosen from the fonts installed on this computer, under Subtitles → Font.", "إضافة ملف خط ليست في هذا المنفذ بعد. خط الترجمة يُختار من الخطوط المثبتة على هذا الحاسب، تحت الترجمة ← الخط."),
    ("Errors only", "الأخطاء فقط"),
    ("Change", "تغيير"),
    ("Set as default player", "تعيين كمشغل افتراضي"),
    ("Dark", "داكن"),
    ("Black", "أسود"),
    ("Light", "فاتح"),
    ("Bar", "شريط"),
    ("Cone", "مخروط"),
    ("Automatic", "تلقائي"),
    ("Detect", "كشف تلقائي"),
    ("None", "بلا"),
    ("Off", "معطّل"),
    ("Current", "الحالي"),
    ("All", "الكل"),
    ("Always", "دائمًا"),
    ("Ask", "اسأل"),
    ("Never", "أبدًا"),
    ("English", "الإنجليزية"),
    ("5 seconds", "5 ثوانٍ"),
    ("10 seconds", "10 ثوانٍ"),
    ("30 seconds", "30 ثانية"),
    ("1 minute", "دقيقة واحدة"),
    ("App", "التطبيق"),
    ("Media", "الوسائط"),
    ("System", "النظام"),
    // her decision of 26 December 2026, changed the same day: a switch reads its state as ON and OFF in Latin
    // letters, wherever it stands (settings_window.rs:1117). The dropdown's own "Off" option is a different row
    // (i18n.rs:201) and still reads «معطّل»; the words for the actions (Stop, Pause, recording) are untouched.
    ("Channel lists", "قوائم القنوات"),
    ("Effects", "المؤثرات"),
    ("Fonts", "الخطوط"),
    ("SoundFonts", "SoundFonts"),
    ("Stations", "المحطات"),
    ("Themes", "المظاهر"),
    ("A-B repeat (set A, set B, off)", "تكرار أ-ب (تحديد أ، تحديد ب، إيقاف)"),
    ("About", "حول"),
    ("Accent color", "لون التمييز"),
    ("Add bookmark", "إضافة علامة مرجعية"),
    ("Add font file…", "إضافة ملف خط…"),
    ("Windows Settings is open on Default apps. Search for a file type such as .mp4 and choose yPlayer. (The portable version does not appear there; use the installer for that.)", "فُتحت إعدادات Windows على صفحة التطبيقات الافتراضية. ابحث عن نوع ملف مثل \u{2066}.mp4\u{2069} واختر yPlayer. (النسخة المحمولة لا تظهر هناك؛ استخدم المثبّت لذلك.)"),
    ("In Finder, select a video or song, press ⌘I (Get Info), choose yPlayer under “Open with” and click “Change All…”. Do this once for each file type, for example .mp4, .mkv and .mp3.", "في Finder اختر فيديو أو أغنية، اضغط \u{2318}I (Get Info)، اختر yPlayer تحت «Open with» ثم اضغط «Change All…». افعل ذلك مرة واحدة لكل نوع ملف، مثل \u{2066}.mp4\u{2069} و\u{2066}.mkv\u{2069} و\u{2066}.mp3\u{2069}."),
    ("yPlayer is not in your app menu yet. Install the .deb, .rpm or Arch package, or add the AppImage to your app menu first (for example with Gear Lever or AppImageLauncher).", "yPlayer ليس في قائمة تطبيقاتك بعد. ثبّت حزمة \u{2066}.deb\u{2069} أو \u{2066}.rpm\u{2069} أو حزمة Arch، أو أضف AppImage إلى قائمة تطبيقاتك أولًا (مثلًا بـGear Lever أو AppImageLauncher)."),
    ("Done: yPlayer now opens {} kinds of video and audio files.", "تم: yPlayer صار يفتح {} نوعًا من ملفات الفيديو والصوت."),
    ("That did not work here (xdg-mime is missing). Choose yPlayer under Default applications in your system settings.", "لم ينجح ذلك هنا (xdg-mime غير موجود). اختر yPlayer تحت «التطبيقات الافتراضية» في إعدادات نظامك."),
    ("Not a valid font file: {}", "ملف خط غير صالح: {}"),
    ("Removed {}", "أُزيل {}"),
    ("Add .ttf, .otf or .woff files to use them for subtitles. They are copied into the app, so you can delete the originals.", "أضف ملفات بامتداد ttf. أو otf. أو woff. لاستخدامها في الترجمة. تُنسخ داخل التطبيق، فيمكنك حذف الأصل."),
    ("Always play with FFmpeg", "التشغيل دائمًا بـ FFmpeg"),
    ("Appearance", "المظهر"),
    ("Audio", "الصوت"),
    ("Audio defaults", "إعدادات الصوت الافتراضية"),
    ("Audio delay", "تأخير الصوت"),
    ("Audio delay + (sound later)", "تأخير الصوت + (الصوت لاحقًا)"),
    ("Audio delay − (sound earlier)", "تأخير الصوت − (الصوت أبكر)"),
    ("Audio sync", "مزامنة الصوت"),
    ("Autoplay next item", "تشغيل العنصر التالي تلقائيًا"),
    ("Background", "الخلفية"),
    ("Background dimming", "تعتيم الخلفية"),
    ("Background opacity", "عتامة الخلفية"),
    ("Built with", "مبني بـ"),
    ("Call the music section \"Audio\"", "تسمية قسم الموسيقى \"الصوت\""),
    ("Chapters and bookmarks", "الفصول والعلامات المرجعية"),
    // menus (controls/MenuItem.qml, Main.qml playerMenu / titleMenu)
    ("About yPlayer {}", "حول yPlayer {}"),
    ("{} selected", "{} محددة"),
    ("Always play .{ext} files with FFmpeg", "شغّل ملفات \u{200E}.{ext} دائمًا بواسطة FFmpeg"),
    ("Add {} items to a playlist…", "أضف {} عناصر إلى قائمة تشغيل…"),
    ("Remove {} items from playlist", "إزالة {} عناصر من قائمة التشغيل"),
    ("Remove {} items from library", "إزالة {} عناصر من المكتبة"),
    ("Compress or convert…", "ضغط أو تحويل…"),
    ("Hide sidebar", "إخفاء الشريط الجانبي"),
    ("Live (Whisper)", "مباشر \u{2066}(Whisper)\u{2069}"),
    ("Mark as watched", "وسم كمُشاهد"),
    ("Move to the Trash", "نقل إلى المهملات"),
    ("Move to the %1", "نقل إلى %1"),
    ("%1 left", "باقي %1"),
    ("Settings…", "الإعدادات…"),
    ("Timing", "التوقيت"),
    ("Faster", "أسرع"),
    ("Open files", "فتح ملفات"),
    ("Open folder", "فتح مجلد"),
    ("Jump to 0–90%", "الانتقال إلى 0–90%"),
    ("Library: home / videos / music / network / playlists / recent", "المكتبة: الرئيسية / الفيديو / الموسيقى / الشبكة / قوائم التشغيل / الأخيرة"),
    ("Subtitle", "الترجمة"),
    ("Playlist", "قائمة التشغيل"),
    ("Pause", "إيقاف مؤقت"),
    ("Stop recording", "إيقاف التسجيل"),
    ("Show interface", "إظهار الواجهة"),
    ("Hide interface", "إخفاء الواجهة"),
    ("Repeat: Off", "التكرار: معطّل"),
    ("Repeat: Current", "التكرار: الحالي"),
    ("Repeat: All", "التكرار: الكل"),
    ("Autoplay next", "تشغيل التالي تلقائيًا"),
    ("Chapters and bookmarks…", "الفصول والعلامات المرجعية…"),
    ("A-B repeat", "تكرار أ-ب"),
    ("Set point A", "تعيين النقطة أ"),
    ("Set point B", "تعيين النقطة ب"),
    ("A-B repeat off", "تكرار أ-ب: معطّل"),
    ("Picture-in-picture", "صورة داخل صورة"),
    ("Syncing subtitles: listening…", "مزامنة الترجمة جارية: الاستماع…"),
    ("Syncing subtitles: %1%", "مزامنة الترجمة جارية: %1%"),
    ("Subtitles synced: %1 s", "تمت مزامنة الترجمة: %1 ث"),
    ("Subtitle sync stopped", "توقفت مزامنة الترجمة"),
    ("Subtitle sync needs ffmpeg: put ffmpeg.exe in yplayer-src next to yPlayer, or in PATH", "مزامنة الترجمة تحتاج ffmpeg: ضع ffmpeg.exe في مجلد yplayer-src بجانب البرنامج، أو في PATH"),
    ("Subtitle sync needs its speech model, and it could not be written to a temporary file", "مزامنة الترجمة تحتاج نموذج الكلام، وتعذرت كتابته في ملف مؤقت"),
    ("Choose a subtitle file first", "اختر ملف ترجمة أولا"),
    ("These subtitles don't seem to belong to this version of the video", "يبدو أن هذه الترجمة لا تنتمي إلى هذه النسخة من الفيديو"),
    ("Couldn't find where the subtitles belong: too little speech here", "تعذر تحديد موضع الترجمة: الكلام قليل هنا"),
    ("The speech detector could not be loaded", "تعذر تحميل كاشف الكلام"),
    ("The sound of this file can't be read", "تعذرت قراءة صوت هذا الملف"),
    ("Playing in picture-in-picture", "يُعرض في نافذة صورة داخل صورة"),
    ("Back to this window", "العودة إلى هذه النافذة"),
    ("Original size (1:1)", "الحجم الأصلي (1:1)"),
    ("360° video", "فيديو 360°"),
    ("Reset 360° view", "إعادة ضبط عرض 360°"),
    ("Aspect ratio", "نسبة العرض"),
    ("Fill", "ملء"),
    ("Rotate 90°", "تدوير 90°"),
    ("Mirror", "انعكاس"),
    ("Video filters…", "مرشّحات الفيديو…"),
    ("Audio track", "مسار الصوت"),
    ("Unmute", "إلغاء الكتم"),
    ("Audio effects…", "تأثيرات الصوت…"),
    ("More settings", "مزيد من الإعدادات"),
    ("Quick settings", "إعدادات سريعة"),
    ("Global settings…", "الإعدادات العامة…"),
    ("Statistics", "الإحصاءات"),
    ("Move to the trash after playing", "نقل إلى المهملات بعد التشغيل"),
    ("Show queue", "إظهار قائمة الانتظار"),
    ("Show library", "إظهار المكتبة"),
    ("Add current to playlist…", "أضف الحالي إلى قائمة تشغيل…"),
    ("New playlist…", "قائمة تشغيل جديدة…"),
    ("Create playlist", "إنشاء قائمة تشغيل"),
    ("Import playlist…", "استيراد قائمة تشغيل…"),
    ("Open media", "فتح وسائط"),
    ("Quit", "إنهاء"),
    ("Open files…", "فتح ملفات…"),
    ("Open folder…", "فتح مجلد…"),
    ("Add media folder…", "إضافة مجلد وسائط…"),
    ("Open network stream…", "فتح بث شبكة…"),
    ("{} s forward", "{} ث للأمام"),
    ("{} s back", "{} ث للخلف"),
    ("Add file…", "إضافة ملف…"),
    ("None in this video", "لا يوجد في هذا الفيديو"),
    ("Delay −0.1 s", "تأخير −0.1 ث"),
    ("Sync automatically", "مزامنة تلقائية"),
    ("Spoken language", "لغة الحوار"),
    ("Live subtitle settings…", "إعدادات الترجمة الحية…"),
    ("Start live subtitles", "بدء الترجمة الحية"),
    ("Search online…", "بحث على الإنترنت…"),
    ("Choose cover…", "اختيار غلاف…"),
    ("Export playlist…", "تصدير قائمة التشغيل…"),
    ("Rename…", "إعادة تسمية…"),
    ("Delete", "حذف"),
    ("Remove from playlist", "إزالة من قائمة التشغيل"),
    ("Remove from library", "إزالة من المكتبة"),
    ("Move up", "تحريك لأعلى"),
    ("Move down", "تحريك لأسفل"),
    ("Sort by name", "الترتيب بالاسم"),
    ("Sort by date", "الترتيب بالتاريخ"),
    ("Select", "تحديد"),
    ("Deselect", "إلغاء التحديد"),
    ("Show in folder", "إظهار في المجلد"),
    ("Manage media folders…", "إدارة مجلدات الوسائط…"),
    ("Find lists in Extensions…", "ابحث عن قوائم في الإضافات…"),
    ("Auto", "تلقائي"),
    ("Original names", "الأسماء الأصلية"),
    ("Remove text from names…", "إزالة نص من الأسماء…"),
    ("Remove text from names", "إزالة نص من الأسماء"),
    ("No name contains this text", "لا يوجد اسم بهذا النص"),
    ("Add to playlist…", "أضف إلى قائمة تشغيل…"),
    ("From a file", "من ملف"),
    ("Shuffle play", "تشغيل عشوائي"),
    // dialogs/MediaInfo.qml and dialogs/Bookmarks.qml
    ("Media information", "معلومات الوسائط"),
    ("File", "الملف"),
    ("Container", "الحاوية"),
    ("Duration", "المدة"),
    ("Chapters", "الفصول"),
    ("Bookmarks", "العلامات المرجعية"),
    ("This file has no chapters.", "لا توجد فصول في هذا الملف."),
    ("Add bookmark here", "أضف علامة هنا"),
    ("Name", "الاسم"),
    ("Chapter {}", "الفصل {}"),
    // controls/Collapse.qml: the folded groups' own two labels, the video tab's and the equalizer's
    ("Expand settings", "إظهار الإعدادات"),
    ("Collapse settings", "طي الإعدادات"),
    ("Color effects", "مؤثرات الألوان"),
    ("Collapse color effects", "طي مؤثرات الألوان"),
    ("Open equalizer", "فتح المعادل"),
    ("Close equalizer", "إغلاق المعادل"),
    ("No bookmarks yet. Press Ctrl+B while playing to add one.", "لا توجد علامات بعد. اضغط Ctrl+B أثناء التشغيل لإضافة واحدة."),
    ("Ctrl+B adds a bookmark while playing, Ctrl+Shift+B opens this window. Shift+N and Shift+P jump to the next and previous chapter or bookmark.", "يضيف Ctrl+B علامة أثناء التشغيل، ويفتح Ctrl+Shift+B هذه النافذة. وينتقل Shift+N وShift+P إلى الفصل أو العلامة التالية والسابقة."),
    ("Character set of subtitle files", "ترميز ملفات الترجمة"),
    ("Check for updates", "التحقق من التحديثات"),
    ("Check for updates automatically", "التحقق من التحديثات تلقائيًا"),
    ("Choose SoundFont", "اختيار SoundFont"),
    ("Clean up titles", "تنظيف العناوين"),
    ("Clear network history", "مسح سجل الشبكة"),
    ("Clear playback positions", "مسح مواضع التشغيل"),
    ("Clear recent items", "مسح العناصر الأخيرة"),
    ("Clear thumbnail cache", "مسح ذاكرة الصور المصغرة"),
    ("Code", "الشيفرة"),
    ("Controls", "التحكم"),
    ("Cover size", "حجم الغلاف"),
    ("Credits", "الشكر والتقدير"),
    ("Cycle audio track", "تبديل المسار الصوتي"),
    ("Cycle subtitle track", "تبديل مسار الترجمة"),
    ("DVD menu", "قائمة DVD"),
    ("Data", "البيانات"),
    ("Default aspect ratio", "نسبة العرض الافتراضية"),
    ("Default player", "المشغل الافتراضي"),
    ("Defaults", "الافتراضيات"),
    ("Deinterlacing", "إزالة التشابك"),
    ("Delay +0.1 s", "تأخير +0.1 ث"),
    ("Delay -0.1 s", "تأخير -0.1 ث"),
    ("Design", "التصميم"),
    ("Diagnostics", "التشخيص"),
    ("Dim watched items", "تعتيم العناصر المشاهدة"),
    ("Double-click in player", "النقر المزدوج في المشغل"),
    ("Drop shadow", "ظل النص"),
    ("Engine", "المحرك"),
    ("Equalizer", "موازن الصوت"),
    ("Equalizer preset", "إعداد موازن الصوت المسبق"),
    ("Extensions", "الإضافات"),
    ("Extra VLC options", "خيارات VLC إضافية"),
    ("Fast seek", "تنقل سريع"),
    ("Figma file", "ملف Figma"),
    ("Film sound while reading", "صوت الفيلم أثناء القراءة"),
    ("Reading subtitles aloud", "قراءة الترجمة بصوت عالٍ"),
    ("Reading aloud off", "القراءة بصوت عالٍ: معطّل"),
    ("Reading aloud is not available on this system", "القراءة بصوت عالٍ غير متاحة على هذا النظام"),
    ("Read aloud: {}", "قراءة بصوت: {}"),
    ("The computer's own voices read the subtitles aloud, also the live subtitles. On Windows these are the narrator voices; more come with a language pack (Settings → Time & language → Speech). Nothing is sent anywhere. Turn it on and off with T.", "أصوات الحاسب نفسها تقرأ الترجمة بصوت عالٍ، وكذلك الترجمة الحية. على Windows هذه أصوات الراوي؛ ويأتي المزيد مع حزمة اللغة (الإعدادات ← الوقت واللغة ← الكلام). لا يُرسل شيء إلى أي مكان. شغّلها وأوقفها بالمفتاح T."),
    ("Slow", "بطيء"),
    ("A little slower", "أبطأ قليلًا"),
    ("A little faster", "أسرع قليلًا"),
    ("Fast", "سريع"),
    ("Fastest", "الأسرع"),
    ("Silent", "صامت"),
    ("Filters", "المرشحات"),
    ("Find more extensions", "البحث عن إضافات أخرى"),
    ("Folder", "المجلد"),
    ("Font", "الخط"),
    ("Format", "الصيغة"),
    ("Fullscreen", "ملء الشاشة"),
    ("General", "عام"),
    ("Generate thumbnails", "إنشاء صور مصغرة"),
    ("Get extensions", "الحصول على إضافات"),
    ("GitHub", "GitHub"),
    ("Global settings", "إعدادات عامة"),
    ("Graphics card", "بطاقة الرسوميات"),
    ("HDR to SDR", "HDR إلى SDR"),
    ("Hardware decoding", "فك الترميز بالعتاد"),
    ("Hide cursor and controls after", "إخفاء المؤشر وعناصر التحكم بعد"),
    ("Hide sidebar while media plays", "إخفاء الشريط الجانبي أثناء التشغيل"),
    ("Hide the mouse cursor", "إخفاء مؤشر الفأرة"),
    ("History", "السجل"),
    ("Hold for 2× speed", "الضغط لسرعة 2×"),
    ("Include audio", "تضمين الصوت"),
    // AboutPage.qml - the About page
    ("Plays with libVLC, the engine of VLC media player. Not made by or affiliated with VideoLAN, the makers of VLC.", "يشغّل بواسطة libVLC، محرّك مشغّل الوسائط VLC. ليس من صنع VideoLAN ولا تابعًا لها، صانعي VLC."),
    ("\"VLC\" and the VLC cone logo are trademarks of VideoLAN.", "«VLC» وشعار مخروط VLC علامتان تجاريتان لـ VideoLAN."),
    ("No updater: this port is built and shipped by hand.", "لا يوجد محدّث: هذا المنفذ يُبنى ويُسلَّم يدويًا."),
    ("© 2026 Stan Otermans · MIT license", "رخصة MIT · © 2026 Stan Otermans"),
    ("Version {} · {} · Rust · libVLC {}", "الإصدار {} · {} · Rust · libVLC {}"),
    // ExtensionsPage.qml - the Add-ons page
    ("No extensions installed.", "لا توجد إضافات مثبّتة."),
    ("Install one below, or drop a .velaext file here.", "ثبّت واحدة من الأسفل، أو أفلِت ملف .velaext هنا."),
    ("Install", "تثبيت"),
    ("No checksum is published for this extension", "لا تُنشر بصمة تحقق لهذا الامتداد"),
    ("Update", "تحديث"),
    ("Installing…", "جارٍ التثبيت…"),
    ("Loading…", "جارٍ التحميل…"),
    ("Try again", "إعادة المحاولة"),
    ("Extensions add colour themes, SoundFonts for MIDI, fonts for subtitles and radio or TV stations. They hold no programs, only that data. Anyone can make one: see “Find more extensions”.", "الإضافات تضيف مظاهر ألوان، وSoundFonts لملفات MIDI، وخطوطًا للترجمة، ومحطات راديو أو تلفاز. لا تحتوي على برامج، بل على تلك البيانات فقط. يمكن لأي شخص أن يصنع واحدة: انظر «العثور على مزيد من الإضافات»."),
    ("No extension engine: .velaext themes, fonts, SoundFonts and stations are not ported.", "لا يوجد محرّك للإضافات: مظاهر .velaext والخطوط وSoundFonts والمحطات غير منقولة في هذا المنفذ."),
    ("Press R (or Shift+R) during playback to record.", "اضغط R \u{2066}(أو Shift+R)\u{2069} أثناء التشغيل للتسجيل."),
    ("The reference declares recAudio and reads it nowhere, so the switch changes nothing there and nothing here.", "المرجع يعلن recAudio ولا يقرأه في أي موضع، لذا لا يغيّر المفتاح شيئًا هناك ولا هنا."),
    ("Install from file…", "التثبيت من ملف…"),
    ("Installed", "المثبتة"),
    ("Interface", "الواجهة"),
    ("Interface language", "لغة الواجهة"),
    ("Clear", "مسح"),
    ("Open", "فتح"),
    ("Browse", "تصفح"),
    ("Not read by this port: no recent list is kept.", "لا يقرأه هذا المنفذ: لا تُحفظ أي قائمة حديثة."),
    ("Not read by this port: the thumbnail files are the reference's own cache.", "لا يقرأه هذا المنفذ: ملفات المصغّرات هي ذاكرة المرجع نفسه."),
    ("Not read by this port: no network history is kept.", "لا يقرأه هذا المنفذ: لا يُحفظ أي سجل للشبكة."),
    ("yPlayer does not collect any data. Everything is stored locally on this device.", "لا يجمع yPlayer أي بيانات. كل شيء محفوظ محليًا على هذا الجهاز."),
    ("Interface size", "حجم الواجهة"),
    ("Keyboard shortcuts", "اختصارات لوحة المفاتيح"),
    ("Language", "اللغة"),
    ("Layout", "التخطيط"),
    ("Left-click in player", "النقر الأيسر في المشغل"),
    ("Library", "المكتبة"),
    ("Library / player", "المكتبة / المشغل"),
    ("Links", "الروابط"),
    ("Links to video sites", "روابط مواقع الفيديو"),
    ("Live subtitles (Whisper)", "الترجمة المباشرة \u{2066}(Whisper)\u{2069}"),
    ("Live subtitles on / off", "الترجمة المباشرة تشغيل / إيقاف"),
    ("Load lyrics (.lrc) automatically", "تحميل الكلمات \u{2066}(.lrc)\u{2069} تلقائيًا"),
    ("Load subtitles automatically", "تحميل الترجمة تلقائيًا"),
    ("Log details", "تفاصيل السجل"),
    ("Log file", "ملف السجل"),
    ("Lyrics", "الكلمات"),
    ("Lyrics text size", "حجم نص الكلمات"),
    ("MIDI", "MIDI"),
    ("Maximum stream quality", "أقصى جودة للبث"),
    ("Maximum volume", "أقصى مستوى للصوت"),
    ("Middle-click in player", "النقر الأوسط في المشغل"),
    ("Mouse", "الفأرة"),
    ("Move files to the trash after playing", "نقل الملفات إلى سلة المهملات بعد التشغيل"),
    ("Music player", "مشغل الموسيقى"),
    ("Mute", "كتم"),
    ("Network", "الشبكة"),
    ("Network buffer", "ذاكرة الشبكة المؤقتة"),
    ("Next", "التالي"),
    ("Next chapter / bookmark", "الفصل / العلامة التالية"),
    ("Next frame", "الإطار التالي"),
    ("Normal speed", "السرعة العادية"),
    ("Online subtitles (OpenSubtitles)", "الترجمة عبر الإنترنت \u{2066}(OpenSubtitles)\u{2069}"),
    ("Open network stream", "فتح بث شبكي"),
    ("Open videos and music with yPlayer", "فتح الفيديو والموسيقى بـ yPlayer"),
    ("OpenSubtitles", "OpenSubtitles"),
    ("Outline color", "لون الحدود"),
    ("Passthrough (Dolby / DTS to receiver)", "تمرير مباشر \u{2066}(Dolby / DTS إلى المستقبل)\u{2069}"),
    ("Performance", "الأداء"),
    ("Picture-in-picture button in the title bar", "زر صورة داخل صورة في شريط العنوان"),
    ("Picture-in-picture on / off", "صورة داخل صورة تشغيل / إيقاف"),
    ("Play / pause", "تشغيل / إيقاف مؤقت"),
    ("Play only the file you choose", "تشغيل الملف الذي تختاره فقط"),
    ("Playback", "التشغيل"),
    ("Playback mode", "وضع التشغيل"),
    ("Player controls", "عناصر تحكم المشغل"),
    ("Power saving", "توفير الطاقة"),
    ("Preferred language", "اللغة المفضلة"),
    ("Previous", "السابق"),
    ("Previous / next", "السابق / التالي"),
    ("Previous chapter / bookmark", "الفصل / العلامة السابقة"),
    ("Previous frame", "الإطار السابق"),
    ("Privacy", "الخصوصية"),
    ("Privacy policy", "سياسة الخصوصية"),
    ("Queue", "قائمة الانتظار"),
    ("Queue beside the video", "قائمة الانتظار بجانب الفيديو"),
    ("Read aloud", "القراءة بصوت عالٍ"),
    ("Read subtitles aloud", "قراءة الترجمة بصوت عالٍ"),
    ("Read subtitles aloud on / off", "قراءة الترجمة بصوت عالٍ تشغيل / إيقاف"),
    ("Record", "تسجيل"),
    ("Recording", "التسجيل"),
    ("Recording folder", "مجلد التسجيل"),
    ("Remember playback position", "تذكر موضع التشغيل"),
    ("Remember recently played", "تذكر ما شُغّل مؤخرًا"),
    ("Remove black bars automatically", "إزالة الأشرطة السوداء تلقائيًا"),
    ("Repeat", "تكرار"),
    ("Report a problem", "الإبلاغ عن مشكلة"),
    ("Rescan", "إعادة الفحص"),
    ("Reset to defaults", "إعادة الضبط إلى الافتراضي"),
    ("Reset video filters", "إعادة ضبط مرشحات الفيديو"),
    ("Resize window to the video", "ملاءمة النافذة لحجم الفيديو"),
    ("Resume where you left off", "المتابعة من حيث توقفت"),
    ("Right-click in player", "النقر الأيمن في المشغل"),
    ("Rounded window corners", "زوايا نافذة مستديرة"),
    ("Set by Windows", "يُضبط من ويندوز"),
    ("As last time", "كما في المرة السابقة"),
    ("Maximized", "مكبَّرة"),
    ("Normal size", "الحجم العادي"),
    ("e.g. en, nl", "مثال: en, nl"),
    ("Start onboarding", "ابدأ الجولة التعريفية"),
    ("Interface language", "لغة الواجهة"),
    ("Save a log", "حفظ السجل"),
    ("Scroll speed", "سرعة التمرير"),
    ("Scroll wheel in player", "عجلة التمرير في المشغل"),
    ("Seek 1 min backward", "رجوع دقيقة واحدة"),
    ("Seek 1 min forward", "تقدم دقيقة واحدة"),
    ("Seek 3 s backward", "رجوع 3 ثوانٍ"),
    ("Seek 3 s forward", "تقدم 3 ثوانٍ"),
    ("Seek 5 min backward", "رجوع 5 دقائق"),
    ("Seek 5 min forward", "تقدم 5 دقائق"),
    ("Seek backward", "رجوع"),
    ("Seek forward", "تقدم"),
    ("Settings", "الإعدادات"),
    ("Sharp upscaling", "رفع الدقة الحاد"),
    ("Show / hide queue", "إظهار / إخفاء قائمة الانتظار"),
    ("Show / hide sidebar", "إظهار / إخفاء الشريط الجانبي"),
    ("Show confirmation and error dialogs", "إظهار نوافذ التأكيد والأخطاء"),
    ("Show details when pointing at a file", "إظهار التفاصيل عند الإشارة إلى ملف"),
    ("Show lyrics", "إظهار الكلمات"),
    ("Show lyrics full-screen for music", "إظهار الكلمات بملء الشاشة للموسيقى"),
    ("Show mini player while browsing", "إظهار المشغل المصغر أثناء التصفح"),
    ("Show preview when hovering the timeline", "إظهار معاينة عند المرور على الشريط الزمني"),
    ("Show the file name in the title bar", "إظهار اسم الملف في شريط العنوان"),
    ("Show the folder in the title bar", "إظهار المجلد في شريط العنوان"),
    ("Show thumbnails", "إظهار الصور المصغرة"),
    ("Show welcome screen again", "إظهار شاشة الترحيب مجددًا"),
    ("Shuffle", "خلط عشوائي"),
    ("Sidebar with labels", "شريط جانبي مع تسميات"),
    ("Sign in with the cookies of", "تسجيل الدخول بملفات تعريف الارتباط من"),
    ("Size", "الحجم"),
    ("Skip interval", "مدة التخطي"),
    ("Skip seconds", "ثواني التخطي"),
    ("Slower", "أبطأ"),
    ("Snapshot", "لقطة"),
    ("Snapshots", "اللقطات"),
    ("Sound only", "الصوت فقط"),
    // the Sound only row's own note: rewritten 25 December 2026 after she ran it on Windows and reported «صافي مزيان،
    // خدم غير الصوت، والشاشة كحلة» - the old text said it had never been run there, which is no longer true.
    ("Plays a video's sound and leaves the picture out. Verified on Windows (0.8.344): :no-video stops the picture, the sound and the timeline carry on, and the stage colour is what shows - black in the dark theme, #d9d8d6 in the light one. Also settable from settings.json with \"audioOnly\": true.", "يشغّل صوت الفيديو ويستغني عن الصورة. مُثبت على ويندوز (0.8.344): يوقف :no-video الصورة، ويبقى الصوت والمدة الزمنية يعملان، وما يظهر هو لون المسرح: أسود في السمة الداكنة، و\u{2066}#d9d8d6\u{2069} في الفاتحة. ويُضبط كذلك من settings.json عبر \u{2066}\"audioOnly\": true\u{2069}."),
    ("SoundFont", "SoundFont"),
    ("SoundFont from an extension", "SoundFont من إضافة"),
    ("Speakers", "مكبرات الصوت"),
    ("Speed", "السرعة"),
    ("Start page", "صفحة البداية"),
    ("Startup", "بدء التشغيل"),
    ("Stop", "إيقاف"),
    ("Streams", "البثوث"),
    ("Subtitle delay +", "تأخير الترجمة +"),
    ("Subtitle delay −", "تأخير الترجمة −"),
    ("Subtitles", "الترجمة"),
    ("Surround sound (5.1 / 7.1)", "صوت محيطي (5.1 / 7.1)"),
    ("Sync subtitles automatically", "مزامنة الترجمة تلقائيًا"),
    ("Text color", "لون النص"),
    ("The buttons beside play", "الأزرار بجانب التشغيل"),
    ("Theme", "المظهر"),
    ("Theme from an extension", "مظهر من إضافة"),
    ("Time", "الوقت"),
    ("Tracks and languages", "المسارات واللغات"),
    ("Translate into English", "الترجمة إلى الإنجليزية"),
    ("Updates", "التحديثات"),
    ("Video", "الفيديو"),
    ("Video decoding", "فك ترميز الفيديو"),
    ("Video quality", "جودة الفيديو"),
    ("Video sites", "مواقع الفيديو"),
    ("Voice", "صوت القراءة"),
    ("Voice volume", "مستوى صوت القراءة"),
    ("Volume", "مستوى الصوت"),
    ("Volume %1%", "مستوى الصوت %1%"),
    ("Volume %1% (maximum)", "مستوى الصوت %1% (الحد الأقصى)"),
    ("Muted", "مكتوم"),
    ("Volume bar shape", "شكل شريط الصوت"),
    ("Volume boost", "تعزيز الصوت"),
    ("Volume down", "خفض الصوت"),
    ("Volume up", "رفع الصوت"),
    ("Watch the video", "مشاهدة الفيديو"),
    ("Waveform in the timeline for music", "موجة الصوت في الشريط الزمني للموسيقى"),
    ("Website", "الموقع"),
    ("What's new", "ما الجديد"),
    ("Window at start", "النافذة عند البدء"),
    ("Your fonts", "خطوطك"),
    ("yt-dlp", "yt-dlp"),
    ("Click Change and press the new key. Esc cancels, Backspace removes the key. A key can belong to one action only.", "انقر «تغيير» ثم اضغط المفتاح الجديد. Esc يلغي، وBackspace يزيل المفتاح. المفتاح ينتمي إلى إجراء واحد فقط."),
    ("How far the mouse wheel scrolls the library, lists and settings. 100% is your system's own speed.", "مدى تمرير عجلة الفأرة للمكتبة والقوائم والإعدادات. 100% تعني سرعة نظامك نفسها."),
    ("Seek", "تنقّل"),
    ("Nothing", "لا شيء"),
    ("Fullscreen on / off", "ملء الشاشة تشغيل / إيقاف"),
    ("Menu", "القائمة"),
    ("Quit yPlayer", "إنهاء yPlayer"),
    ("Press a key…", "اضغط مفتاحًا…"),
    ("No key", "بلا مفتاح"),
    ("Like VLC’s own setting. Jumps to the nearest keyframe instead of the exact moment: quicker in large files, less precise. Applies from the next file on.", "مثل إعداد VLC نفسه. ينتقل إلى أقرب إطار مفتاحي بدل اللحظة الدقيقة: أسرع في الملفات الكبيرة، وأقل دقة. يُطبَّق بدءًا من الملف التالي."),
    ("File types (extensions) that VLC reads and decodes with FFmpeg, for files that don't play well otherwise. Separate them with commas. Also in the right-click menu of a file.", "أنواع الملفات (امتداداتها) التي يقرأها VLC ويفك ترميزها بواسطة FFmpeg، للملفات التي لا تُشغَّل جيدًا بدونها. افصل بينها بفواصل. وهي أيضًا في قائمة الزر الأيمن على الملف."),
    ("How much of a stream yPlayer loads ahead before it plays. More helps against stuttering on a slow or unsteady connection, but a stream takes longer to start. HLS and DASH streams (.m3u8, .mpd, most streaming sites) already keep about 15 seconds themselves, so for those only 30 and 60 seconds make a difference. Applies from the next stream on.", "مقدار ما يحمّله yPlayer من البث قبل أن يبدأ تشغيله. الزيادة تخفّف التقطيع على اتصال بطيء أو غير ثابت، لكنها تؤخّر بدء البث. بثوث HLS وDASH \u{2066}(ملفات .m3u8 و.mpd، ومعظم مواقع البث)\u{2069} تحتفظ بنحو 15 ثانية بنفسها، فلا يغيّر فيها إلا 30 و60 ثانية. يُطبَّق بدءًا من البث التالي."),
    ("VLC command-line options for settings that aren't in yPlayer, separated by spaces, e.g. --network-caching=60000. Options that work per file apply from the next file on, the others after a restart. Options VLC doesn't know are ignored.", "خيارات سطر أوامر VLC لإعدادات غير موجودة في yPlayer، مفصولة بمسافات، مثل --network-caching=60000. الخيارات التي تعمل لكل ملف تُطبَّق بدءًا من الملف التالي، والباقي بعد إعادة التشغيل. والخيارات التي لا يعرفها VLC تُتجاهَل."),
    ("For streams that come in several qualities (HLS and DASH, such as .m3u8, and YouTube): the stream never plays above this, which saves data and work. Applies from the next stream on.", "للبثوث التي تأتي بعدة جودات \u{2066}(HLS وDASH، مثل .m3u8، ويوتيوب)\u{2069}: لا يُشغَّل البث أبدًا بجودة أعلى من هذه، فيوفّر بذلك البيانات والجهد. يُطبَّق بدءًا من البث التالي."),
    ("A file on this computer that plays to its end goes to the Recycle Bin (Windows) or the Trash, and out of the library. Handy for episodes you only watch once. Undo puts it back; it also stays in the Recycle Bin or Trash until you empty it. Streams and links are never touched.", "الملف الموجود على هذا الحاسوب ينتقل عند انتهاء تشغيله إلى سلة المحذوفات (في ويندوز) أو إلى المهملات، ويخرج من المكتبة. مفيد للحلقات التي تشاهدها مرة واحدة. التكرار يعيده، ويبقى في السلة حتى تفرغها. البثوث والروابط لا تُمس أبدًا."),
    ("Nothing else is queued after it. Off: the other files of the same list play next.", "لا يُضاف شيء آخر إلى قائمة الانتظار بعده. وعند تعطيله، تُشغَّل بعده بقية ملفات القائمة نفسها."),
    ("1 second", "ثانية واحدة"),
    ("3 seconds", "3 ثوانٍ"),
    ("60 seconds", "60 ثانية"),
    ("Best available", "الأفضل المتاح"),
    ("Default", "افتراضي"),
    ("Fill (crop)", "ملء (قص)"),
    ("Stretch", "تمديد"),
    ("On", "تشغيل"),
    ("e.g. tgv, bik", "مثال: tgv، bik"),
    ("e.g. --network-caching=60000", "مثال: ‎--network-caching=60000"),
    ("HDR videos (HDR10, HLG) are mapped to your screen's normal range, so their colours and brightness look right instead of flat and pale. Off: the picture as it is in the file.", "تُحوَّل فيديوهات HDR \u{2066}(HDR10 وHLG)\u{2069} إلى المدى العادي لشاشتك، فتبدو ألوانها وسطوعها صحيحين بدل أن تكون باهتة ومسطحة. عند التعطيل: الصورة كما هي في الملف."),
    ("Black bars inside the video (letterbox or pillarbox) are cut off. yPlayer finds them in the first seconds and after a seek. Your own crop (Video → Crop) goes first.", "تُقطع الأشرطة السوداء داخل الفيديو (الأفقية أو العمودية). يجدها yPlayer في الثواني الأولى وبعد كل انتقال. القص الذي تضبطه أنت (الفيديو ← القص) يأتي أولًا."),
    ("Removes the comb lines of interlaced video (old TV recordings, DVDs). Automatic only does it for interlaced video; Off saves processing power.", "يزيل خطوط التمشيط من الفيديو المتشابك \u{2066}(تسجيلات التلفزيون القديمة وأقراص DVD)\u{2069}. «تلقائي» يفعله للفيديو المتشابك فقط، و«معطّل» يوفّر طاقة المعالجة."),
    ("Plays only the sound of videos, without decoding the picture: saves battery, for example to listen to a documentary.", "يشغّل صوت الفيديو فقط دون فك ترميز الصورة: يوفّر البطارية، مثلًا للاستماع إلى فيلم وثائقي."),
    ("Decodes video with less work (H.264's in-loop filter skipped, faster decoding, no post-processing): a slightly less sharp picture, but less battery and fan noise, and smoother on slow computers.", "يفك ترميز الفيديو بجهد أقل \u{2066}(تخطّي المرشّح الداخلي في H.264، فك ترميز أسرع، بلا معالجة لاحقة)\u{2069}: صورة أقل حِدّة قليلًا، لكن استهلاك بطارية أقل وضجيج مروحة أخفض، وسلاسة أعلى على الحواسيب البطيئة."),
    ("Scales low-resolution videos up with a sharper method and sharpens the edges (AMD FidelityFX's RCAS).", "يكبّر الفيديوهات منخفضة الدقة بطريقة أكثر حِدّة ويشدّد الحواف \u{2066}(RCAS من AMD FidelityFX)\u{2069}."),
    ("Flat", "مسطح"),
    ("Classical", "كلاسيكي"),
    ("Club", "نادي"),
    ("Dance", "رقص"),
    ("Full bass", "جهير كامل"),
    ("Bass & treble", "جهير وحاد"),
    ("Full treble", "حاد كامل"),
    ("Headphones", "سماعات"),
    ("Large hall", "قاعة كبيرة"),
    ("Live", "مباشر"),
    ("Party", "حفلة"),
    ("Pop", "بوب"),
    ("Reggae", "ريجي"),
    ("Rock", "روك"),
    ("Ska", "سكا"),
    ("Soft", "ناعم"),
    ("Soft rock", "روك ناعم"),
    ("Techno", "تكنو"),
    ("Custom", "مخصص"),
    ("Preamp", "التضخيم"),
    ("Media folders", "مجلدات الوسائط"),
    ("Add folder", "إضافة مجلد"),
    ("No media folders yet. Add a folder to see your videos and music in the library automatically.", "لا مجلدات وسائط بعد. أضف مجلدًا لترى فيديوهاتك وموسيقاك في المكتبة تلقائيًا."),
    // NetworkPage.qml: the yt-dlp rows (this port draws them disabled), the streams and their note
    ("Play them", "تشغيلها"),
    ("Play them, and any web page", "تشغيلها، وأي صفحة ويب"),
    ("Not downloaded", "لم يُنزَّل"),
    ("Download", "تنزيل"),
    ("Update now", "تحديث الآن"),
    ("Downloading… %1%", "جارٍ التنزيل… %1%"),
    ("Updating…", "جارٍ التحديث…"),
    ("Version %1", "الإصدار %1"),
    ("Open…", "فتح…"),
    ("No streams opened yet.", "لم يُفتح أي بث بعد."),
    // the icon buttons' tips (IconButton.qml `tip`, every one of them a qsTr in the reference)
    ("Play", "تشغيل"),
    ("Remove", "إزالة"),
    ("Close", "إغلاق"),
    ("Back", "رجوع"),
    ("Forward", "تقدُّم"),
    ("Search", "بحث"),
    ("Sort", "ترتيب"),
    ("More", "المزيد"),
    ("Rescan", "إعادة الفحص"),
    ("Add media", "إضافة وسائط"),
    ("Menu", "القائمة"),
    ("Minimize", "تصغير"),
    ("Maximize", "تكبير"),
    ("Restore", "استعادة"),
    ("Hide queue (Q)", "إخفاء القائمة \u{2066}(Q)\u{2069}"),
    ("Clear queue", "إفراغ القائمة"),
    ("Shuffle", "عشوائي"),
    ("Repeat", "تكرار"),
    ("Sidebar (Q)", "الشريط الجانبي \u{2066}(Q)\u{2069}"),
    ("Full screen (F)", "ملء الشاشة \u{2066}(F)\u{2069}"),
    ("Exit full screen (F)", "إنهاء ملء الشاشة \u{2066}(F)\u{2069}"),
    ("Mute (M)", "كتم \u{2066}(M)\u{2069}"),
    ("Unmute (M)", "إلغاء الكتم \u{2066}(M)\u{2069}"),
    ("Add a channel list", "إضافة قائمة قنوات"),
    ("Grid / list", "شبكة / قائمة"),
    ("Open advanced settings", "فتح الإعدادات المتقدمة"),
    // the control bar, the queue, the mini player and the rail's own tips
    ("Pause (Space)", "إيقاف مؤقت (مسافة)"),
    ("Play (Space)", "تشغيل (مسافة)"),
    ("Previous (P)", "السابق \u{2066}(P)\u{2069}"),
    ("Next (N)", "التالي \u{2066}(N)\u{2069}"),
    ("%1 moved to the %2", "نُقل %1 إلى %2"),
    ("Undo", "تراجع"),
    ("Trash", "المهملات"),
    ("Extensions add colour themes, SoundFonts for MIDI, fonts for subtitles and radio or TV stations. They hold no programs, only that data.", "تضيف الإضافات مظاهر ألوان، وملفات SoundFont لـ MIDI، وخطوطًا للترجمة، ومحطات راديو أو تلفزيون. ولا تحتوي على برامج، بل على تلك البيانات وحدها."),
    ("Hidden controls still work with the keyboard. Press F1 for all shortcuts.", "تظل أدوات التحكم المخفية تعمل بلوحة المفاتيح. اضغط F1 لكل الاختصارات."),
    ("Press Y or use the button in the corner of the player to switch between the cover and the lyrics.", "اضغط Y أو استخدم الزر في زاوية المشغّل للتبديل بين الغلاف والكلمات."),
    ("(optional)", "(اختياري)"),
    ("All media", "كل الوسائط"),
    ("Clear selection", "إلغاء التحديد"),
    ("Compress or convert", "ضغط أو تحويل"),
    ("Could not move %1 to the %2", "لم يُنقل %1 إلى %2"),
    ("Languages as two-letter codes (en, nl, de …) or names (English, Dutch), separated by commas.", "اللغات برموز من حرفين \u{2066}(en, nl, de …)\u{2069} أو بأسمائها \u{2066}(English, Dutch)\u{2069}، مفصولة بفواصل."),
    ("Link or file", "رابط أو ملف"),
    ("Network URL", "عنوان الشبكة"),
    ("New playlist", "قائمة تشغيل جديدة"),
    ("Nothing found.", "لا شيء مطابق."),
    ("Only files on this computer can go to the %1", "ملفات هذا الحاسوب فقط تذهب إلى %1"),
    ("Original size", "الحجم الأصلي"),
    ("Play another media synchronously", "تشغيل وسائط أخرى بالتزامن"),
    ("Playlist details", "تفاصيل قائمة التشغيل"),
    ("Playlist name", "اسم قائمة التشغيل"),
    ("Plays the audio of this file or URL together with the stream, for example a separate audio track.", "يشغّل صوت هذا الملف أو العنوان مع البث، مثل مسار صوتي منفصل."),
    ("Remove folder?", "إزالة المجلد؟"),
    ("Search subtitles online", "البحث عن ترجمة عبر الإنترنت"),
    ("Select files", "تحديد ملفات"),
    ("Set point A ({})", "تعيين النقطة أ \u{2066}({})\u{2069}"),
    ("Set point B ({})", "تعيين النقطة ب \u{2066}({})\u{2069}"),
    ("Speed (scroll to change, middle click for 1×)", "السرعة (مرّر للتغيير، والنقر الأوسط للسرعة العادية)"),
    ("The files themselves will not be deleted.", "لن تُحذف الملفات نفسها."),
    ("The playlist will be saved and shown with this name and cover.", "ستُحفظ قائمة التشغيل وتُعرض بهذا الاسم والغلاف."),
    ("The playlist will be saved and shown with this name.", "ستُحفظ قائمة التشغيل وتُعرض بهذا الاسم."),
    ("The video (%1 × %2) is bigger than the screen", "الفيديو \u{2066}(%1 × %2)\u{2069} أكبر من الشاشة"),
    ("These files will be added to the playlist.", "ستُضاف هذه الملفات إلى قائمة التشغيل."),
    ("You can enter multiple links, one per line.", "يمكنك إدخال عدة روابط، رابط في كل سطر."),
    ("e.g. https://www.example.com/stream.m3u8", "مثال: https://www.example.com/stream.m3u8"),
    ("Cancel", "إلغاء"),
    ("Add", "إضافة"),
    ("Select all", "تحديد الكل"),
    ("Open Extensions", "فتح الإضافات"),
    ("Run in background", "تشغيل في الخلفية"),
    ("Resume", "متابعة"),
    ("Drop to add", "أفلت للإضافة"),
    ("Save", "حفظ"),
    ("Nothing is playing", "لا شيء يُشغَّل"),
    ("Log in", "تسجيل الدخول"),
    ("Log out", "تسجيل الخروج"),
    ("OK", "حسنًا"),
    ("Cannot play this file: %1", "لا يمكن تشغيل هذا الملف: %1"),
    ("Resuming from %1", "المتابعة من %1"),
    ("This stream has one quality: %1 × %2", "لهذا البث جودة واحدة: \u{2066}%1 × %2\u{2069}"),
    ("Quality: %1p", "الجودة: %1p"),
    ("Still working in the background: %1", "ما زال يعمل في الخلفية: %1"),
    ("Subtitle delay %1 s", "تأخير الترجمة %1 ث"),
    // the quick panel's own row tables (QuickPanel.qml's filters, picture, audio and subtitle pages): these labels
    // reach the drawer from that table and had no entry, so they were drawn as written (0.8.308)
    ("Preset", "إعداد مسبق"),
    ("Picture preset", "إعداد الصورة المسبق"),
    ("Subtitle preset", "إعداد الترجمة المسبق"),
    ("Subtitle track", "مسار الترجمة"),
    ("Load file", "تحميل ملف"),
    ("Search online", "البحث عبر الإنترنت"),
    ("Live subtitles", "الترجمة المباشرة"),
    ("Whisper listens to what is playing and writes what is said, on this computer; nothing is sent anywhere. Turn it on and off with V. It needs a model: Tiny is the fastest, Base is the one to start with, Small and Large v3 Turbo are better and slower. Download one below, or choose a model file you already have.", "يستمع Whisper إلى ما يُشغَّل ويكتب ما يُقال، على هذا الحاسب؛ ولا يُرسل شيء إلى أي مكان. شغّلها وأوقفها بالمفتاح V. وتحتاج نموذجاً: Tiny الأسرع، وBase هو الذي يُبدأ به، وSmall وLarge v3 Turbo أفضل وأبطأ. نزّل واحداً أدناه، أو اختر ملف نموذج لديك."),
    ("Model file", "ملف النموذج"),
    ("Model", "النموذج"),
    ("Download the model", "تنزيل النموذج"),
    ("Download", "تنزيل"),
    ("Choose a model file", "اختيار ملف نموذج"),
    ("Model file (advanced)", "ملف النموذج (متقدم)"),
    ("Downloading the model…", "جارٍ تنزيل النموذج…"),
    ("Choose…", "اختيار…"),
    ("Live subtitles on", "الترجمة المباشرة تعمل"),
    ("No model file: choose one in Settings → Subtitles", "لا يوجد ملف نموذج: اختر واحداً من الإعدادات ← الترجمة"),
    ("Start", "تشغيل"),
    ("Synchronization", "المزامنة"),
    ("Subtitle delay", "تأخير الترجمة"),
    ("Subtitle speed", "سرعة الترجمة"),
    ("Duration factor", "معامل المدة"),
    ("Picture", "الصورة"),
    ("Brightness", "السطوع"),
    ("Contrast", "التباين"),
    ("Saturation", "التشبع"),
    ("Gamma", "جاما"),
    ("Hue", "تدرج اللون"),
    ("Grayscale", "التدرج الرمادي"),
    ("Sepia intensity", "شدة السيبيا"),
    ("Sharpen", "الحدة"),
    ("Remove black bars", "إزالة الأشرطة السوداء"),
    ("Crop", "الاقتصاص"),
    ("Rotate", "التدوير"),
    ("Zoom", "التكبير"),
    ("Negative", "السلبي"),
    ("Posterize", "تقليل الألوان"),
    ("Film grain", "حبيبات الفيلم"),
    ("Compressor", "الضاغط"),
    ("Threshold", "العتبة"),
    ("Ratio", "النسبة"),
    ("Attack", "زمن الهجوم"),
    ("Release", "زمن الإفلات"),
    ("Knee", "نقطة الانحناء"),
    ("Make-up gain", "كسب التعويض"),
    ("Dry", "الجاف"),
    ("Wet", "المبلل"),
    ("Dry mix", "مزج الجاف"),
    ("Delay", "التأخير"),
    ("Feedback", "التغذية الراجعة"),
    ("Damp", "التخميد"),
    ("Width", "العرض"),
    ("Crossfeed", "التغذية المتقاطعة"),
    ("Spatial audio (reverb)", "الصوت المكاني (الصدى)"),
    ("Stereo widening", "توسيع الستيريو"),
    ("Audio delay %1%2 ms", "تأخير الصوت \u{2066}%1%2\u{2069} مللي ثانية"),
    ("Speed %1×", "السرعة %1×"),
    ("A-B repeat: A set at %1", "تكرار أ-ب: حُددت أ عند %1"),
    ("A-B repeat: %1 - %2", "تكرار أ-ب: \u{2066}%1 - %2\u{2069}"),
    ("Recording saved to %1", "حُفظ التسجيل في %1"),
    // PlayerView.qml:176-188 (#rec): the badge that shows while a recording runs
    ("REC", "تسجيل"),
    ("Recording started", "بدأ التسجيل"),
    ("Rescanning the library…", "جارٍ إعادة فحص المكتبة…"),
    ("Media folder added", "أُضيف مجلد الوسائط"),
    ("No files in this folder", "لا توجد ملفات في هذا المجلد"),
    ("No lyrics", "لا توجد كلمات"),
    ("Subtitles: %1", "الترجمة: %1"),
    ("Play in a new window", "تشغيل في نافذة جديدة"),
    ("Open files in a new window", "فتح الملفات في نافذة جديدة"),
    ("A file you open from a folder gets its own window, and what plays goes on. Off: it opens in the window that is already there.", "الملف الذي تفتحه من مجلد يأخذ نافذة خاصة به، والذي يعمل يبقى يعمل. عند الإطفاء: يفتح في النافذة الموجودة."),
    ("Image-based subtitles are not supported", "الترجمات الصورية غير مدعومة"),
    ("No lyrics found", "لم يُعثر على كلمات"),
    ("Loading subtitles…", "جارٍ تحميل الترجمة…"),
    ("Play all", "تشغيل الكل"),
    ("Picture-in-picture not available", "صورة داخل صورة غير متاحة"),
    ("Title {}", "العنوان {}"),
    ("Saved: {}", "حُفظ: {}"),
    ("%1  ·  %2 × %3", "%1  ·  \u{2066}%2 × %3\u{2069}"),
    ("Subtitle loaded · %1 downloads left today", "حُمّلت الترجمة · بقي %1 تنزيلًا اليوم"),
    ("Playlist \"%1\" created", "أُنشئت قائمة التشغيل «%1»"),
    ("Added to %1", "أُضيف إلى %1"),
    ("Shuffle: %1", "الخلط: %1"),
    ("Nothing to shuffle", "لا يوجد شيء لخلطه عشوائياً"),
    // the OSD and tray lines: every one of them through tr() or fill(), each with its Arabic (her rule, 2026-12-25)
    ("Speed {}×", "السرعة {}×"),
    ("Repeat all", "تكرار الكل"),
    ("Repeat one", "تكرار العنصر"),
    ("Repeat off", "التكرار: معطّل"),
    ("Could not read playlist: {}", "تعذرت قراءة قائمة التشغيل: {}"),
    ("No playable files in {}", "لا توجد ملفات قابلة للتشغيل في {}"),
    ("Playlist \"{}\" imported", "تم استيراد قائمة التشغيل «{}»"),
    ("Playlist exported", "تم تصدير قائمة التشغيل"),
    ("Could not write the playlist", "تعذرت كتابة قائمة التشغيل"),
    ("Snapshot saved", "تم حفظ اللقطة"),
    ("Snapshot failed", "تعذر حفظ اللقطة"),
    ("Sharp upscaling on", "التحسين الحاد مُفعّل"),
    ("Sharp upscaling off", "التحسين الحاد مُعطّل"),
    ("Interface hidden \u{2013} press Ctrl+\\ to show it again", "الواجهة مخفية، اضغط Ctrl+\\ لإظهارها من جديد"),
    ("Interface visible", "الواجهة ظاهرة"),
    ("Cannot play this file", "تعذر تشغيل هذا الملف"),
    ("{} can't be played now. It may be off the air, or not available in your country.", "{} لا يمكن تشغيلها الآن، قد تكون متوقفة عن البث أو غير متاحة في بلدك."),
    // dialogs that were falling back to English
    ("Type a size in MB", "اكتب حجماً بالميغابايت"),
    ("Done — compressed to {}p ({size})", "تم — ضُغط إلى {}p ({size})"),
    ("Done — compressed to {size} (under {} MB)", "تم — ضُغط إلى {size} (أقل من {} ميغابايت)"),
    ("Could not make it: {err}", "تعذر إنشاؤه: {err}"),
    ("Original: {}", "الأصل: {}"),
    ("Search: \"{q}\"", "البحث: «{q}»"),
    ("Compressing {} to {}p", "جارٍ الضغط: {} إلى {}p"),
    ("Compressing {} to under {} MB", "جارٍ الضغط: {} إلى أقل من {} ميغابايت"),
    ("The file is already smaller than that ({})", "الملف أصغر من ذلك بالفعل ({})"),
    (" (two passes)", " (مرورَان)"),
    ("Still working in the background: {}", "ما زال يعمل في الخلفية: {}"),
    ("The channel list could not be loaded. Check the link and your connection", "تعذر تحميل قائمة القنوات، تحقّق من الرابط واتصالك"),
    ("The channel list is too big", "قائمة القنوات كبيرة جداً"),
    ("Enter the link to an .m3u list, or choose a file", "أدخل رابط قائمة .m3u أو اختر ملفاً"),
    ("Online subtitle search is not available in this build.", "البحث عن ترجمات عبر الإنترنت غير متاح في هذه النسخة."),
    ("Unknown language. Use two-letter codes like en or nl.", "لغة غير معروفة، استعمل رمزاً من حرفين مثل en أو nl."),
    ("Searching…", "جارٍ البحث…"),
    ("No subtitles found. Try a shorter title or another language.", "لم توجد ترجمات، جرّب عنواناً أقصر أو لغة أخرى."),
    ("Username", "اسم المستخدم"),
    ("Password", "كلمة المرور"),
    ("Logged in to OpenSubtitles as {}.", "تم الدخول إلى OpenSubtitles باسم {}."),
    ("Downloading subtitles needs a free OpenSubtitles.com account (20 downloads per day). Searching works without one. Your password is not stored.", "تنزيل الترجمة يحتاج حساباً مجانياً في OpenSubtitles.com (20 تنزيل في اليوم). البحث يعمل بدون حساب. كلمة المرور لا تُحفظ."),
    ("Repeat: %1", "التكرار: %1"),
    ("Verified on Windows (0.8.344): the reference's own :no-video stops the picture and the sound keeps playing, with the timeline running. What shows where the picture was is the stage colour, as PlayerView.qml draws it - black in the dark theme, #d9d8d6 in the light one. Set it from the player's menu, or from settings.json with \"audioOnly\": true.", "مُثبت على ويندوز (0.8.344): خيار :no-video نفسه في الأصل يوقف الصورة ويبقى الصوت يعمل، والمدة الزمنية تجري. وما يظهر مكان الصورة هو لون المسرح كما يرسمه PlayerView.qml: أسود في السمة الداكنة، و\u{2066}#d9d8d6\u{2069} في الفاتحة. يُضبط من قائمة المشغّل، أو من settings.json عبر \u{2066}\"audioOnly\": true\u{2069}."),
    ("End of the list", "نهاية القائمة"),
    ("Link copied", "نُسخ الرابط"),
    ("Loading the channel list…", "جارٍ تحميل قائمة القنوات…"),
    ("No valid URL entered", "لم يُدخل عنوان صالح"),
    ("Nothing to take a snapshot of", "لا شيء لأخذ لقطة منه"),
    ("Play a video first", "شغّل فيديو أولًا"),
    ("Play something first", "شغّل شيئًا أولًا"),
    // Engine.qml:183 showDvdMenu(): its two lines
    ("No DVD is playing", "لا يوجد قرص DVD قيد التشغيل"),
    // Main.qml:1220-1221: the disc's header and its titles
    ("DVD", "DVD"),
    ("Point B must come after point A", "يجب أن تأتي النقطة ب بعد النقطة أ"),
    ("Recording not possible", "التسجيل غير ممكن"),
    ("that type", "هذا النوع"),
    ("those types", "هذه الأنواع"),
    ("{}: this port does not use {} yet.", "{}: هذا الإصدار لا يستعمل {} بعد."),
    ("Extensions add colour themes, SoundFonts for MIDI, fonts for subtitles and radio or TV stations. They hold no programs, only that data. Anyone can make one: see \u{201c}Find more extensions\u{201d}.", "الإضافات تضيف سمات ألوان، وSoundFont لملفات MIDI، وخطوطًا للترجمة، ومحطات راديو أو تلفاز. لا تحتوي على برامج، بل على تلك البيانات فقط. يمكن لأي شخص صنع واحدة: انظر «ابحث عن إضافات أخرى»."),
    ("Video filters reset", "أُعيد ضبط مرشّحات الفيديو"),
    ("Nothing found", "لا شيء مطابق"),
    ("Try a different search term.", "جرّب كلمة بحث أخرى."),
    ("No channels found", "لا قنوات"),
    ("Playlist is empty", "قائمة التشغيل فارغة"),
    ("Right-click a video or song and choose \"Add to playlist\".", "انقر بزر الفأرة الأيمن على فيديو أو أغنية واختر «إضافة إلى قائمة التشغيل»."),
    ("Network streams", "بث الشبكة"),
    ("Open a URL (http/https, including .m3u8 streams).", "افتح عنوانًا \u{2066}(http/https، بما في ذلك بث .m3u8)\u{2069}."),
    ("Nothing played yet", "لم يُشغَّل شيء بعد"),
    ("Recently played media will appear here.", "ستظهر هنا الوسائط التي شُغّلت حديثًا."),
    ("No music yet", "لا موسيقى بعد"),
    ("Add a media folder or drag audio files here.", "أضف مجلد وسائط أو اسحب ملفات صوتية إلى هنا."),
    ("No media yet", "لا وسائط بعد"),
    ("Add a media folder, drag files here or open a file.", "أضف مجلد وسائط، أو اسحب ملفات إلى هنا، أو افتح ملفًا."),
    ("Add media folder", "إضافة مجلد وسائط"),
    ("Network stream…", "بث شبكة…"),
    ("Title", "العنوان"),
    ("Artist / album", "الفنان / الألبوم"),
    ("No colour picker: the accent colour is read from settings.json.", "لا منتقي ألوان: يُقرأ لون التمييز من settings.json."),
    ("No file-association writer: this port does not register itself.", "لا كاتب لاقترانات الملفات: هذا الإصدار لا يسجّل نفسه."),
    ("No updater: this port is built and shipped by hand.", "لا محدّث: يُبنى هذا الإصدار ويُسلَّم يدويًا."),
    ("No welcome screen: this port has no onboarding.", "لا شاشة ترحيب: لا توجد تهيئة أولى في هذا الإصدار."),
    ("No ffmpeg log: this port writes its own log (log.rs).", "لا سجل ffmpeg: يكتب هذا الإصدار سجله الخاص \u{2066}(log.rs)\u{2069}."),
    ("No key engine: keys.rs handles the reference's default keys and nothing rebinds them.", "لا محرك مفاتيح: يتولى keys.rs مفاتيح الأصل الافتراضية ولا شيء يعيد ربطها.'"),
    ("No mouse engine: the player takes the reference's fixed click and wheel actions.", "لا محرك فأرة: يأخذ المشغّل إجراءات النقر والعجلة الثابتة من الأصل.'"),
    ("Resetting the port's video filter chain is not wired to a row yet.", "إعادة ضبط سلسلة مرشّحات الفيديو في هذا الإصدار غير موصولة بأي صف بعد.'"),
    ("No crop, rotate, zoom or mirror: the picture is shown as it comes.", "لا قصّ ولا تدوير ولا تكبير ولا انعكاس: تُعرض الصورة كما هي."),
    ("No audio-output choice: the libVLC output is left at its default.", "لا اختيار لمخرج الصوت: يُترك مخرج libVLC على وضعه الافتراضي."),
    ("This build reads .srt files saved as UTF-8; other character sets come with the next subtitle stage.", "يقرأ هذا الإصدار ملفات .srt المحفوظة بترميز UTF-8؛ أما الترميزات الأخرى فمع مرحلة الترجمة القادمة."),
    ("No delay engine: libVLC's audio and subtitle delays are not set by this port.", "لا محرك تأخير: لا يضبط هذا الإصدار تأخير الصوت والترجمة في libVLC.'"),
    ("No font engine and no colour picker: this port draws subtitles with one built-in font, and reads subColor/subOutline from settings.json.", "لا محرك خطوط ولا منتقي ألوان: يرسم هذا الإصدار الترجمة بخط واحد مدمج، ويقرأ subColor/subOutline من settings.json."),
    ("No Whisper engine: live subtitles are not ported.", "لا محرك Whisper: الترجمة الفورية غير منقولة."),
    ("No voice engine on this system: there are no voices to choose, so reading aloud stays off.", "لا محرك نطق على هذا النظام: لا توجد أصوات للاختيار، لذلك تبقى القراءة بصوت عالٍ متوقفة."),
    ("No OpenSubtitles client: online subtitles are not ported.", "لا عميل OpenSubtitles: الترجمة عبر الإنترنت غير منقولة."),
    ("The lyrics view draws at one size: there is no size setting behind this row yet.", "تُرسم شاشة الكلمات بحجم واحد: لا يوجد إعداد حجم وراء هذا الصف بعد."),
    ("No yt-dlp: links to video sites are not resolved by this port.", "لا yt-dlp: لا يحلّ هذا الإصدار روابط مواقع الفيديو."),
    ("No URL dialog: this port plays files and folders only.", "لا نافذة عنوان: يشغّل هذا الإصدار الملفات والمجلدات فقط."),
    ("The project's own repository does not exist yet, so this link is disabled.", "مستودع المشروع نفسه غير موجود بعد، لذا هذا الرابط معطّل.'"),
    ("No extension engine: .velaext themes, fonts, SoundFonts and stations are not ported.", "لا محرك إضافات: مظاهر .velaext والخطوط وSoundFonts والمحطات غير منقولة."),
    ("No decoder choice: the hardware-decoding option is not passed to libVLC.", "لا اختيار لفك الترميز: لا يُمرَّر خيار فك الترميز العتادي إلى libVLC."),
    ("Windows' own per-app graphics preference (Settings → System → Display → Graphics) is written by the reference into the registry for yPlayer's own exe; this port does not write it, so the choice would not reach Windows.", "يكتب الأصل تفضيل الرسوميات الخاص بويندوز لكل تطبيق \u{2066}(الإعدادات ← النظام ← العرض ← الرسوميات)\u{2069} في السجل لملف yPlayer التنفيذي؛ وهذا الإصدار لا يكتبه، فلن يصل الاختيار إلى ويندوز.'"),
    ("The reference declares recAudio and reads it nowhere, so the switch changes nothing there and nothing here.", "يعلن الأصل recAudio ولا يقرأه في أي موضع، فلا يغيّر المفتاح شيئًا هناك ولا هنا."),
    ("No browser opener: this port opens files and folders only.", "لا فتح للمتصفح: يفتح هذا الإصدار الملفات والمجلدات فقط."),
    ("The compressor, spatial audio and stereo widening work in the player's quick settings (Audio tab). This page does not draw its own rows for them yet.", "يعمل الضاغط والصوت المحيط وتوسيع الستيريو في الإعدادات السريعة للمشغّل \u{2066}(تبويب الصوت)\u{2069}. وهذه الصفحة لا ترسم صفوفها الخاصة بها بعد.'"),
    ("Adding a font file is not in this port yet. The subtitle font is chosen from the fonts installed on this computer, under Subtitles → Font.", "إضافة ملف خط ليست في هذا الإصدار بعد. يُختار خط الترجمة من الخطوط المثبتة على هذا الحاسوب، تحت الترجمة ← الخط."),
    ("Started, but this port's clock and seek bar do not follow a picture-less file yet: the picture goes and the time stays at 0.", "بدأ، لكن ساعة هذا الإصدار وشريط التقدّم لا يتابعان ملفًا بلا صورة بعد: تذهب الصورة ويبقى الوقت عند 0.'"),
    ("No MIDI engine: SoundFonts are not loaded.", "لا محرك MIDI: لا تُحمَّل ملفات SoundFont."),
    ("Not read by this port: {key}.", "لا يقرأه هذا الإصدار: {key}."),
    ("Recycle Bin", "سلة المحذوفات"),
    ("%1 is back", "عاد %1"),
    ("Could not put %1 back. It is still in the %2.", "لم يُرجع %1. ما زال في %2."),
    ("Back %1 s", "رجوع %1 ث"),
    ("Forward %1 s", "تقدّم %1 ث"),
    ("Quality", "الجودة"),
    ("Video: %1 × %2", "الفيديو: \u{2066}%1 × %2\u{2069}"),
    ("Top", "أعلى"),
    ("Bottom", "أسفل"),
    ("Left", "يسار"),
    ("Right", "يمين"),
    ("Remove from queue", "إزالة من القائمة"),
    // the TV channels page's own lines (0.8.310): drawn as written until now
    ("Watch TV channels", "شاهد قنوات التلفزة"),
    ("Add the channel list (.m3u) of your provider, or get a list of free public channels under Extensions.", "أضف قائمة قنوات مزوّدك (m3u.)، أو احصل على قائمة قنوات عامة مجانية من صفحة الإضافات."),
    ("Add a channel list", "إضافة قائمة قنوات"),
    ("Back to player", "الرجوع إلى المشغّل"),
    ("Library / player (L)", "المكتبة / المشغّل \u{2066}(L)\u{2069}"),
    ("Queue (Q)", "القائمة \u{2066}(Q)\u{2069}"),
    // the Network page's three explanations, as they are written in the reference
    ("A link to a page on YouTube, Vimeo, Twitch, SoundCloud and other sites plays through yt-dlp, a free program that finds the video behind the page. Any web page: also links to other sites (yt-dlp knows over a thousand).", "يُشغَّل الرابط المؤدي إلى صفحة على يوتيوب أو فيميو أو تويتش أو ساوندكلاود وغيرها من المواقع عبر yt-dlp، وهو برنامج مجاني يجد الفيديو الكامن خلف الصفحة. أما أي صفحة ويب: فتعمل أيضًا مع روابط مواقع أخرى \u{2066}(يعرف yt-dlp أكثر من ألف منها)\u{2069}."),
    ("Downloaded once from yt-dlp's own page on GitHub (about 18 MB) and checked, the first time a link to a video site plays, or here. It updates itself once a week, because sites change often.", "يُنزَّل مرة واحدة من صفحة yt-dlp نفسها على GitHub (نحو 18 ميغابايت) ويُفحص، عند تشغيل رابط موقع فيديو لأول مرة، أو من هنا. ويحدّث نفسه مرة كل أسبوع، لأن المواقع تتغير كثيرًا."),
    ("For videos that need you to be signed in: age-restricted videos on YouTube, and videos on Twitter/X or Facebook. yt-dlp uses the cookies of the browser you choose, where you are signed in to that site. It reads them on this computer; nothing is sent anywhere else. Firefox works best: on Windows, Chrome, Edge and Brave lock their cookies while they are open.", "للفيديوهات التي تتطلب تسجيل الدخول: الفيديوهات المقيّدة بالعمر على يوتيوب، وفيديوهات تويتر/X أو فيسبوك. يستخدم yt-dlp ملفات تعريف الارتباط الخاصة بالمتصفح الذي تختاره، حيث تكون مسجلًا الدخول إلى ذلك الموقع. يقرأها على هذا الحاسوب؛ ولا يُرسل شيء إلى أي مكان آخر. فايرفوكس هو الأفضل: في ويندوز تقفل Chrome وEdge وBrave ملفات تعريف الارتباط الخاصة بها ما دامت مفتوحة."),
    // the Performance page
    ("Let Windows decide", "دع ويندوز يقرر"),
    ("High performance", "الأداء العالي"),
    ("Applies after a restart of yPlayer", "يسري بعد إعادة تشغيل yPlayer"),
    ("Decodes video on the graphics card instead of the processor: much less work for 4K and HEVC films, so a laptop stays cooler and quieter. Automatic uses Direct3D 11 (DXVA2 on older systems). Off: only the processor, for a graphics driver that shows a wrong picture. Applies at once.", "يفك ترميز الفيديو على كرت الرسوميات بدلًا من المعالج: عمل أقل بكثير لأفلام 4K وHEVC، فيبقى الحاسوب المحمول أبرد وأهدأ. يستخدم «تلقائي» Direct3D 11 \u{2066}(وDXVA2 على الأنظمة الأقدم)\u{2069}. أما «معطّل»: المعالج وحده، لتعريف رسوميات يعرض صورة خاطئة. يسري فورًا."),
    ("Decodes video on the graphics card instead of the processor: much less work for 4K and HEVC films, so a laptop stays cooler and quieter. Automatic uses Direct3D 11 (DXVA2 on older systems). Off: only the processor, for a graphics driver that shows a wrong picture. Applies at once. On Linux, Automatic uses the processor: choose VA-API to decode on the graphics card.", "يفك ترميز الفيديو على كرت الرسوميات بدلًا من المعالج: عمل أقل بكثير لأفلام 4K وHEVC، فيبقى الحاسوب المحمول أبرد وأهدأ. يستخدم «تلقائي» Direct3D 11 \u{2066}(وDXVA2 على الأنظمة الأقدم)\u{2069}. أما «معطّل»: المعالج وحده، لتعريف رسوميات يعرض صورة خاطئة. يسري فورًا. في لينكس يستخدم «تلقائي» المعالج: اختر VA-API لفك الترميز على كرت الرسوميات."),
    ("On a computer with two graphics cards (a laptop with built-in and gaming graphics): which one yPlayer uses. Power saving keeps the battery going longer, High performance handles the heaviest videos. This is Windows' own setting for yPlayer (Settings → System → Display → Graphics) and applies after yPlayer is restarted.", "في حاسوب بكرتَي رسوميات (حاسوب محمول برسوميات مدمجة ورسوميات للألعاب): أيّهما يستخدمه yPlayer. «توفير الطاقة» يُطيل عمر البطارية، و«الأداء العالي» يتعامل مع أثقل الفيديوهات. هذا إعداد ويندوز نفسه الخاص بـ yPlayer (الإعدادات ← النظام ← العرض ← الرسوميات) ويسري بعد إعادة تشغيل yPlayer."),
    // player/StatsPanel.qml's ten rows (#171), added 25 December 2026 after the panel was photographed and its
    // labels were still the reference's English: every one of them is a qsTr in StatsPanel.qml, so every one of
    // them is Arabic here. "Left out by yPlayer" carries the program's name in the drawn English, as the rest do.
    ("Decoder output", "خرج فاكّ الترميز"),
    ("Decoded", "الإطارات المفكوكة ترميزًا"),
    ("Shown by libVLC", "المعروضة من libVLC"),
    ("Lost (late)", "المفقودة (متأخرة)"),
    ("To the window", "إلى النافذة"),
    ("Left out by yPlayer", "المتروكة من yPlayer"),
    ("Damaged data", "بيانات تالفة"),
    ("Input", "المدخل"),
    ("Screen", "الشاشة"),
    ("audio lost", "صوت مفقود"),
    ("refreshes not known", "معدل التحديث غير معروف"),
    // ---- the sixty-five, added 25 December 2026 after she read the consolidated list and said «خاصهم ترجمة» ----
    (r#"Smaller"#, r#"الأصغر"#),
    (r#"Target size"#, r#"حجم مستهدف"#),
    (r#"Video format"#, r#"صيغة الفيديو"#),
    (r#"Audio only"#, r#"الصوت فقط"#),
    (r#"Convert"#, r#"تحويل"#),
    (r#"As it is"#, r#"كما هو"#),
    (r#"A lower resolution: a much smaller file that still looks good on a phone or in a chat."#, r#"دقة أقل: ملف أصغر بكثير يبقى واضحًا على الهاتف وفي المحادثات."#),
    (r#"Under this size, for upload limits (Discord, WhatsApp, e-mail). The sound quality follows from the size and the length."#, r#"أقل من هذا الحجم، لحدود الرفع (ديسكورد، واتساب، البريد). تتبع جودة الصوت الحجم والمدة."#),
    (r#"Under this size, for upload limits (Discord, WhatsApp, e-mail). The quality and resolution follow from the size and the length."#, r#"أقل من هذا الحجم، لحدود الرفع (ديسكورد، واتساب، البريد). تتبع الجودة والدقة الحجم والمدة."#),
    (r#"The same picture in another video format."#, r#"الصورة نفسها بصيغة فيديو أخرى."#),
    (r#"The same sound in another audio format."#, r#"الصوت نفسه بصيغة صوت أخرى."#),
    (r#"Only the sound, as an audio file."#, r#"الصوت وحده، في ملف صوتي."#),
    ("The picture had stopped. Vela now decodes this video on the processor.", "توقفت الصورة. سيعالج yPlayer هذا الفيديو على المعالج من الآن."),
    (r#"How many lines high the new video is. 1080p and 720p look sharp on a laptop or TV; 480p and 360p are fine on a phone and in chats; 240p and 144p are only for the smallest files (the picture gets blurry). The size after each is an estimate, from a short trial of this video."#, r#"كم سطرًا يبلغ ارتفاع الفيديو الجديد. 1080p و720p حادّان على الحاسوب أو التلفاز؛ و480p و360p مناسبان للهاتف والمحادثات؛ و240p و144p لأصغر الملفات فقط (تصبح الصورة ضبابية). الحجم بعد كل منها تقديري، من تجربة قصيرة لهذا الفيديو."#),
    (r#"The new file stays just under this size. The smaller the size and the longer the video, the lower the quality: a few minutes fit well in 10 MB, a whole film needs a few hundred."#, r#"يبقى الملف الجديد تحت هذا الحجم بقليل. وكلما صغر الحجم وطال الفيديو انخفضت الجودة: بضع دقائق تتسع في 10 ميغابايت، والفيلم الكامل يحتاج بضع مئات."#),
    (r#"Pictures per second. As it is keeps the original (best). 24 and 25 suit films and series, 30 most phone videos, 60 games and sport (smooth, but a bigger file). A lower rate than the original makes the file a little smaller."#, r#"الصور في الثانية. «كما هو» يحتفظ بالأصل (الأفضل). 24 و25 يناسبان الأفلام والمسلسلات، و30 معظم فيديوهات الهاتف، و60 الألعاب والرياضة (أكثر سلاسة، لكن الملف أكبر). والمعدل الأقل من الأصل يصغّر الملف قليلًا."#),
    (r#"MP4 plays everywhere (phones, browsers, chats, TVs): the safe choice. MKV keeps more inside (several audio and subtitle tracks) and suits players on a computer. MOV is Apple's own: for iPhone, iMovie and Final Cut."#, r#"MP4 يعمل في كل مكان (الهواتف والمتصفحات والمحادثات والتلفازات): الخيار الآمن. وMKV يحفظ أكثر (عدة مسارات صوت وترجمة) ويناسب المشغلات على الحاسوب. وMOV صيغة آبل: للآيفون وiMovie وFinal Cut."#),
    (r#"MP3 plays everywhere. M4A (AAC) sounds a little better at the same size (Apple devices). FLAC keeps every detail but is several times bigger. WAV is uncompressed: the biggest, for editing."#, r#"MP3 يعمل في كل مكان. وM4A (AAC) يبدو أفضل قليلًا بالحجم نفسه (أجهزة آبل). وFLAC يحفظ كل التفاصيل لكنه أكبر عدة مرات. وWAV غير مضغوط: الأكبر، للتحرير."#),
    (r#"MP3 plays everywhere. M4A (AAC) sounds a little better at the same size."#, r#"MP3 يعمل في كل مكان. وM4A (AAC) يبدو أفضل قليلًا بالحجم نفسه."#),
    (r#"Original: {}"#, r#"الأصل: {}"#),
    (r#"Type a size in MB"#, r#"اكتب حجمًا بالميغابايت"#),
    (r#"The file is already smaller than that ({})"#, r#"الملف أصغر من ذلك بالفعل ({})"#),
    (r#"Could not make it: {err}"#, r#"تعذر إنشاؤه: {err}"#),
    (r#"(two passes)"#, r#"(مرورَان)"#),
    (r#"Still working in the background: {}"#, r#"لا يزال يعمل في الخلفية: {}"#),
    (r#"{} is still being made."#, r#"لا يزال {} قيد الإنشاء."#),
    (r#"Keep going in the background"#, r#"استمر في الخلفية"#),
    (r#"Online subtitle search is not available in this build."#, r#"البحث عن ترجمة عبر الإنترنت غير متاح في هذه النسخة."#),
    (r#"Unknown language. Use two-letter codes like en or nl."#, r#"لغة غير معروفة. استخدم رمزًا من حرفين مثل en أو nl."#),
    (r#"Logging in…"#, r#"جارٍ تسجيل الدخول…"#),
    (r#"OpenSubtitles did not accept the login. Check your username and password."#, r#"لم يقبل OpenSubtitles تسجيل الدخول. تحقّق من اسم المستخدم وكلمة المرور."#),
    (r#"Download limit reached for today. It resets at midnight (UTC)."#, r#"بلغت حد التنزيل لهذا اليوم. يتجدّد منتصف الليل (UTC)."#),
    (r#"Log in with a free OpenSubtitles.com account to download subtitles."#, r#"سجّل الدخول بحساب مجاني على OpenSubtitles.com لتنزيل الترجمات."#),
    (r#"Your OpenSubtitles login has ended. Log in again to download subtitles."#, r#"انتهى تسجيل دخولك إلى OpenSubtitles. سجّل الدخول من جديد لتنزيل الترجمات."#),
    (r#"OpenSubtitles is busy right now. Try again in a moment."#, r#"OpenSubtitles مشغول الآن. حاول بعد قليل."#),
    (r#"Could not reach OpenSubtitles."#, r#"تعذر الوصول إلى OpenSubtitles."#),
    (r#"OpenSubtitles answered with an error."#, r#"أجاب OpenSubtitles بخطأ."#),
    (r#"Could not save the subtitle file."#, r#"تعذر حفظ ملف الترجمة."#),
    (r#"The address api.opensubtitles.com was not found. Some internet providers block it: another DNS server (such as 1.1.1.1) or a VPN can help."#, r#"لم يُعثر على العنوان api.opensubtitles.com. بعض مزوّدي الإنترنت يحجبونه: قد يساعد خادم DNS آخر (مثل 1.1.1.1) أو شبكة VPN."#),
    (r#"The connection was refused. A firewall, or your internet provider, may block api.opensubtitles.com."#, r#"رُفض الاتصال. قد يحجب جدار حماية أو مزوّد الإنترنت api.opensubtitles.com."#),
    (r#"OpenSubtitles did not answer in time."#, r#"لم يجب OpenSubtitles في الوقت المحدد."#),
    (r#"No secure connection was possible. A virus scanner, or your internet provider, may be in between. ({text})"#, r#"تعذر اتصال آمن. قد يكون ماسح فيروسات أو مزوّد الإنترنت بينك وبينه. ({text})"#),
    (r#"the login was refused ({message})"#, r#"رُفض تسجيل الدخول ({message})"#),
    (r#"Downloading subtitles needs a free OpenSubtitles.com account (20 downloads per day). Searching works without one. Your password is not stored."#, r#"يتطلب تنزيل الترجمات حسابًا مجانيًا على OpenSubtitles.com (20 تنزيلًا يوميًا). والبحث يعمل بلا حساب. وكلمة المرور لا تُحفظ."#),
    (r#"Logged in to OpenSubtitles as {}."#, r#"تم تسجيل الدخول إلى OpenSubtitles باسم {}."#),
    (r#"Username"#, r#"اسم المستخدم"#),
    (r#"Password"#, r#"كلمة المرور"#),
    (r#"This is a web page, not a channel list. Use the link to the .m3u file itself"#, r#"هذه صفحة ويب، لا قائمة قنوات. استخدم رابط ملف .m3u نفسه."#),
    (r#"This is a single stream, not a channel list. Open it with «Open network stream»"#, r#"هذا بث واحد، لا قائمة قنوات. افتحه عبر «فتح بث شبكي»."#),
    (r#"No channels found in this list"#, r#"لا توجد قنوات في هذه القائمة."#),
    (r#"The channel list could not be loaded (the server answered {code})"#, r#"تعذر تحميل قائمة القنوات (أجاب الخادم بالرمز {code})."#),
    (r#"The channel list could not be loaded. Check the link and your connection"#, r#"تعذر تحميل قائمة القنوات. تحقّق من الرابط واتصالك."#),
    (r#"The channel list is too big"#, r#"قائمة القنوات كبيرة جدًا."#),
    (r#"File not found"#, r#"الملف غير موجود."#),
    (r#"Enter the link to an .m3u list, or choose a file"#, r#"أدخل رابط قائمة .m3u، أو اختر ملفًا."#),
    (r#"Could not read playlist: {}"#, r#"تعذرت قراءة قائمة التشغيل: {}"#),
    (r#"No playable files in {}"#, r#"لا ملفات قابلة للتشغيل في {}"#),
    (r#"Playlist «{}» imported"#, r#"تم استيراد قائمة التشغيل «{}»."#),
    (r#"Continue from {}?"#, r#"المتابعة من {}؟"#),
    (r#"{} updated to {}"#, r#"تم تحديث {} إلى {}"#),
    (r#"{} installed"#, r#"تم تثبيت {}"#),
    (r#"All files"#, r#"كل الملفات"#),
    (r#"Cover image"#, r#"صورة الغلاف"#),
    (r#"Channel list"#, r#"قائمة قنوات"#),
    (r#"Add subtitle file"#, r#"إضافة ملف ترجمة"#),
    (r#"yPlayer extensions"#, r#"إضافات yPlayer"#),
];

/// The Arabic for a drawn English line, or the line itself when the table has no entry for it.
/// The one place a drawn English string passes through on its way to the screen: the Arabic when the interface is in
/// Arabic and the line is in the table, the English otherwise.
/// The item count in the reference's own places (the bar, the side panel): Arabic counts one, two and three-up
/// differently - عنصر واحد, عنصران, then the plural - and the leading RLM keeps the Latin digit on the right of the
/// word, which the bare string would not do in a right-to-left run.
pub fn count_label(n: usize) -> String {
    // Card.qml:68 draws "0 items" like any other plural, so an empty folder or playlist still carries its chip. The
    // four Arabic shapes are the same ones every other counted phrase uses.
    format!("\u{200F}{}", count(n, "%1 items", "لا عناصر", "عنصر واحد", "عنصران", "%1 عناصر", "%1 عنصرًا"))
}

/// A counted phrase said as a status line: "3 items added", in the four Arabic shapes.
pub fn added(n: usize) -> String {
    count(n, "%1 item(s) added", "لم يُضَف شيء", "أُضيف عنصر واحد", "أُضيف عنصران", "أُضيف %1 عناصر", "أُضيف %1 عنصرًا")
}

/// A counted phrase in Arabic, in one place: one takes the singular, two the dual, three to ten the plural, and
/// eleven and up the singular accusative. `en` is the phrase the English build draws, with `%1` for the number; the
/// four Arabic forms are the same phrase in those four shapes. Every counted string in the selection bar and the
/// selection menu goes through here, so the two can never disagree.
pub fn count(n: usize, en: &str, zero: &str, one: &str, two: &str, few: &str, many: &str) -> String {
    if !rtl() {
        return en.replace("%1", &n.to_string());
    }
    // her rule, 28 December 2026: none takes its own phrase, one the singular, two the dual, three to ten the plural,
    // eleven and up the singular accusative
    match n {
        0 => zero.to_string(),
        1 => one.to_string(),
        2 => two.to_string(),
        3..=10 => few.replace("%1", &n.to_string()),
        _ => many.replace("%1", &n.to_string()),
    }
}


/// A translated template with its `{}` filled in, in order: `fill("Compressing {} to {}p", &[name, height])`. The
/// template is the table's key, so a sentence with a value in it is still one entry rather than a format string the
/// table can never match.
pub fn fill(template: &str, args: &[&str]) -> String {
    let mut out = tr(template).to_string();
    for a in args {
        if let Some(i) = out.find("{}") {
            out.replace_range(i..i + 2, a);
        }
    }
    out
}

pub fn tr(s: &str) -> &str {
    if !rtl() {
        return s;
    }
    if let Some((_, a)) = AR.iter().find(|(e, _)| *e == s) {
        return a;
    }
    if let Some((_, a)) = AR_SETTINGS.iter().find(|(e, _)| *e == s) {
        return a;
    }
    s
}


/// The x of a fraction along a bar: measured from the bar's left in the normal build, from its right in yPlayerRTL,
/// so a timeline and a volume bar fill towards the side a line ends at.
pub fn bar_x(rect: egui::Rect, f: f32) -> f32 {
    if rtl() {
        rect.right() - rect.width() * f
    } else {
        rect.left() + rect.width() * f
    }
}

/// The fraction a pointer sits at on that same bar.
pub fn bar_f(rect: egui::Rect, x: f32) -> f32 {
    if rtl() {
        (rect.right() - x) / rect.width()
    } else {
        (x - rect.left()) / rect.width()
    }
}

#[cfg(test)]
mod osd_lines {
    use super::*;

    /// The three lines added for Main.qml:193/318/596 and :655 and :1246: each is a filled template, so the test
    /// proves the Arabic the screen gets, not only that a row exists.
    #[test]
    fn the_status_lines_fill_in_arabic() {
        set_lang("ar");
        assert_eq!(tr("Rescanning the library…"), "جارٍ إعادة فحص المكتبة…");
        assert_eq!(tr("Media folder added"), "أُضيف مجلد الوسائط");
        assert_eq!(tr("Picture-in-picture not available"), "صورة داخل صورة غير متاحة");
        assert_eq!(fill("Title {}", &["2"]), "العنوان 2");
        assert_eq!(fill("Saved: {}", &["clip.mp4"]), "حُفظ: clip.mp4");
        set_lang("en");
    }

    /// Her rule of 28 December 2026: none, one, two, three to ten, eleven and up.
    #[test]
    fn a_counted_phrase_takes_its_arabic_shape() {
        set_lang("ar");
        assert_eq!(added(0), "لم يُضَف شيء");
        assert_eq!(added(1), "أُضيف عنصر واحد");
        assert_eq!(added(2), "أُضيف عنصران");
        assert_eq!(added(5), "أُضيف 5 عناصر");
        assert_eq!(added(10), "أُضيف 10 عناصر");
        assert_eq!(added(11), "أُضيف 11 عنصرًا");
        assert_eq!(added(250), "أُضيف 250 عنصرًا");
        assert_eq!(count_label(1), "\u{200F}عنصر واحد");
        assert_eq!(count_label(4), "\u{200F}4 عناصر");
        assert_eq!(count_label(12), "\u{200F}12 عنصرًا");
        set_lang("en");
        assert_eq!(added(5), "5 item(s) added");
        assert_eq!(count_label(5), "\u{200F}5 items");
    }
}

#[cfg(test)]
pub fn all_ar_strings() -> Vec<&'static str> {
    // every Arabic line the interface can draw, for the parley measurement: both tables, values only
    let mut out: Vec<&'static str> = AR.iter().map(|(_, v)| *v).collect();
    out.extend(AR_SETTINGS.iter().map(|(_, v)| *v));
    out
}

#[cfg(test)]
mod sweep {
    use super::*;

    /// Every Arabic line in the table, shaped, checked for the fault classes rather than for instances of them: a mark
    /// with no letter under it, a lam-alef pair taking the wrong alef's ligature or no ligature at all, an alef maqsura
    /// that does not come out as one of its two forms, and a base Arabic letter left unshaped.
    ///
    /// The lam-alef ligature has an isolated and a final codepoint per alef (U+FEFB/U+FEFC for ا, FEF7/FEF8 for أ,
    /// FEF9/FEFA for إ, FEF5/FEF6 for آ); a lam that joins the letter before it takes the final one. Counting only the
    /// isolated form flags every joined word in the table, which is how this test first read.
    #[test]
    fn every_arabic_string_shapes_clean() {
        let mut bad: Vec<String> = Vec::new();
        for s in all_ar_strings() {
            let out = crate::shape::shape(s).into_owned();
            let cps: Vec<char> = out.chars().collect();
            for (i, c) in cps.iter().enumerate() {
                let u = *c as u32;
                let is_mark = (0x064B..=0x0655).contains(&u) || u == 0x0670;
                if !is_mark {
                    continue;
                }
                let under = i > 0 && {
                    let p = cps[i - 1] as u32;
                    (0x0620..=0x06FF).contains(&p) || (0xFE70..=0xFEFC).contains(&p)
                };
                if !under {
                    bad.push(format!("mark U+{u:04X} with no letter under it: {s}"));
                    break;
                }
            }
            for (a, iso, fin) in [
                ('ا', '\u{FEFB}', '\u{FEFC}'),
                ('أ', '\u{FEF7}', '\u{FEF8}'),
                ('إ', '\u{FEF9}', '\u{FEFA}'),
                ('آ', '\u{FEF5}', '\u{FEF6}'),
            ] {
                let n_in = s.matches(&format!("ل{a}")).count();
                let n_out = cps.iter().filter(|c| **c == iso || **c == fin).count();
                if n_in != n_out {
                    bad.push(format!("lam+{a}: {n_in} in, {n_out} ligatures: {s}"));
                }
            }
            let n_maksura = s.matches('ى').count();
            let n_shaped = cps.iter().filter(|c| **c == '\u{FEEF}' || **c == '\u{FEF0}').count();
            if n_maksura != n_shaped {
                bad.push(format!("alef maqsura: {n_maksura} in, {n_shaped} shaped: {s}"));
            }
            // U+0621 ء and U+0640 ـ stay themselves in correct Arabic: the hamza never joins a neighbour, and the
            // tatweel is a kashida, not a letter with a joined form. Every other codepoint in this range has
            // presentation forms in the font, so one of them coming back unshaped is a real fault.
            let base: Vec<char> = cps
                .iter()
                .copied()
                .filter(|c| (0x0620..=0x064A).contains(&(*c as u32)) && *c != '\u{0621}' && *c != '\u{0640}')
                .collect();
            if !base.is_empty() {
                let list: String = base.iter().map(|c| format!("U+{:04X} ", *c as u32)).collect();
                bad.push(format!("base letters left unshaped ({list}): {s}"));
            }
        }
        for b in &bad {
            println!("SWEEP {b}");
        }
        assert!(bad.is_empty(), "{} strings with a fault", bad.len());
    }
}
