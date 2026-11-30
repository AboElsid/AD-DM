use eframe::egui;

use crate::models::AppLanguage;

pub fn install_arabic_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    const EMBEDDED_FONT: &[u8] = include_bytes!("../../assets/arabic_font.ttf");
    fonts
        .font_data
        .insert("ibm_plex_arabic".to_owned(), egui::FontData::from_static(EMBEDDED_FONT));
    if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        fam.insert(0, "ibm_plex_arabic".to_owned());
    }
    if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        fam.push("ibm_plex_arabic".to_owned());
    }
    ctx.set_fonts(fonts);
}

fn is_arabic(c: char) -> bool {
    matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

fn forms(c: char) -> Option<(char, char, Option<char>, Option<char>)> {
    Some(match c {
        'ء' => ('\u{FE80}', '\u{FE80}', None, None),
        'آ' => ('\u{FE81}', '\u{FE82}', None, None),
        'أ' => ('\u{FE83}', '\u{FE84}', None, None),
        'ؤ' => ('\u{FE85}', '\u{FE86}', None, None),
        'إ' => ('\u{FE87}', '\u{FE88}', None, None),
        'ئ' => ('\u{FE89}', '\u{FE8A}', Some('\u{FE8B}'), Some('\u{FE8C}')),
        'ا' => ('\u{FE8D}', '\u{FE8E}', None, None),
        'ب' => ('\u{FE8F}', '\u{FE90}', Some('\u{FE91}'), Some('\u{FE92}')),
        'ة' => ('\u{FE93}', '\u{FE94}', None, None),
        'ت' => ('\u{FE95}', '\u{FE96}', Some('\u{FE97}'), Some('\u{FE98}')),
        'ث' => ('\u{FE99}', '\u{FE9A}', Some('\u{FE9B}'), Some('\u{FE9C}')),
        'ج' => ('\u{FE9D}', '\u{FE9E}', Some('\u{FE9F}'), Some('\u{FEA0}')),
        'ح' => ('\u{FEA1}', '\u{FEA2}', Some('\u{FEA3}'), Some('\u{FEA4}')),
        'خ' => ('\u{FEA5}', '\u{FEA6}', Some('\u{FEA7}'), Some('\u{FEA8}')),
        'د' => ('\u{FEA9}', '\u{FEAA}', None, None),
        'ذ' => ('\u{FEAB}', '\u{FEAC}', None, None),
        'ر' => ('\u{FEAD}', '\u{FEAE}', None, None),
        'ز' => ('\u{FEAF}', '\u{FEB0}', None, None),
        'س' => ('\u{FEB1}', '\u{FEB2}', Some('\u{FEB3}'), Some('\u{FEB4}')),
        'ش' => ('\u{FEB5}', '\u{FEB6}', Some('\u{FEB7}'), Some('\u{FEB8}')),
        'ص' => ('\u{FEB9}', '\u{FEBA}', Some('\u{FEBB}'), Some('\u{FEBC}')),
        'ض' => ('\u{FEBD}', '\u{FEBE}', Some('\u{FEBF}'), Some('\u{FEC0}')),
        'ط' => ('\u{FEC1}', '\u{FEC2}', Some('\u{FEC3}'), Some('\u{FEC4}')),
        'ظ' => ('\u{FEC5}', '\u{FEC6}', Some('\u{FEC7}'), Some('\u{FEC8}')),
        'ع' => ('\u{FEC9}', '\u{FECA}', Some('\u{FECB}'), Some('\u{FECC}')),
        'غ' => ('\u{FECD}', '\u{FECE}', Some('\u{FECF}'), Some('\u{FED0}')),
        'ف' => ('\u{FED1}', '\u{FED2}', Some('\u{FED3}'), Some('\u{FED4}')),
        'ق' => ('\u{FED5}', '\u{FED6}', Some('\u{FED7}'), Some('\u{FED8}')),
        'ك' => ('\u{FED9}', '\u{FEDA}', Some('\u{FEDB}'), Some('\u{FEDC}')),
        'ل' => ('\u{FEDD}', '\u{FEDE}', Some('\u{FEDF}'), Some('\u{FEE0}')),
        'م' => ('\u{FEE1}', '\u{FEE2}', Some('\u{FEE3}'), Some('\u{FEE4}')),
        'ن' => ('\u{FEE5}', '\u{FEE6}', Some('\u{FEE7}'), Some('\u{FEE8}')),
        'ه' => ('\u{FEE9}', '\u{FEEA}', Some('\u{FEEB}'), Some('\u{FEEC}')),
        'و' => ('\u{FEED}', '\u{FEEE}', None, None),
        'ى' => ('\u{FEEF}', '\u{FEF0}', None, None),
        'ي' => ('\u{FEF1}', '\u{FEF2}', Some('\u{FEF3}'), Some('\u{FEF4}')),
        'ـ' => ('\u{0640}', '\u{0640}', Some('\u{0640}'), Some('\u{0640}')),
        _ => return None,
    })
}

fn connects_left(c: char) -> bool {
    forms(c).map(|(_, _, init, _)| init.is_some()).unwrap_or(false)
}

pub fn shape_arabic(input: &str) -> String {
    if !input.chars().any(is_arabic) {
        return input.to_string();
    }

    let chars: Vec<char> = input.chars().collect();
    let mut shaped: Vec<char> = Vec::with_capacity(chars.len());
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if c == 'ل' && i + 1 < chars.len() {
            let prev_conn = i > 0 && connects_left(chars[i - 1]);
            let lig = match chars[i + 1] {
                'ا' => Some(if prev_conn { '\u{FEFC}' } else { '\u{FEFB}' }),
                'أ' => Some(if prev_conn { '\u{FEF8}' } else { '\u{FEF7}' }),
                'إ' => Some(if prev_conn { '\u{FEFA}' } else { '\u{FEF9}' }),
                'آ' => Some(if prev_conn { '\u{FEF6}' } else { '\u{FEF5}' }),
                _ => None,
            };
            if let Some(l) = lig {
                shaped.push(l);
                i += 2;
                continue;
            }
        }

        if let Some((iso, fin, init, med)) = forms(c) {
            let prev_conn = i > 0 && connects_left(chars[i - 1]);
            let next_ar = i + 1 < chars.len() && forms(chars[i + 1]).is_some();
            let ch = match (prev_conn, next_ar) {
                (true, true) => med.unwrap_or(fin),
                (true, false) => fin,
                (false, true) => init.unwrap_or(iso),
                (false, false) => iso,
            };
            shaped.push(ch);
        } else {
            let mirrored = match c {
                '(' => ')',
                ')' => '(',
                '[' => ']',
                ']' => '[',
                '{' => '}',
                '}' => '{',
                _ => c,
            };
            shaped.push(mirrored);
        }
        i += 1;
    }

    let mut tokens: Vec<String> = Vec::new();
    let mut buf = String::new();
    let mut in_ltr = false;

    let is_strong_ltr = |ch: char| ch.is_ascii_alphanumeric() || matches!(ch, '.' | ':' | '/' | '_' | '%');
    let is_weak_ltr_joiner = |ch: char| matches!(ch, ' ' | '+' | '-');

    for idx in 0..shaped.len() {
        let ch = shaped[idx];
        let mut is_ltr = is_strong_ltr(ch);
        if !is_ltr && in_ltr && is_weak_ltr_joiner(ch) {
            let mut next_idx = idx + 1;
            while next_idx < shaped.len() && is_weak_ltr_joiner(shaped[next_idx]) {
                next_idx += 1;
            }
            if next_idx < shaped.len() && is_strong_ltr(shaped[next_idx]) {
                is_ltr = true;
            }
        }
        if buf.is_empty() {
            in_ltr = is_ltr;
            buf.push(ch);
        } else if is_ltr == in_ltr {
            buf.push(ch);
        } else {
            if !in_ltr {
                tokens.push(buf.chars().rev().collect());
            } else {
                tokens.push(buf);
            }
            buf = String::from(ch);
            in_ltr = is_ltr;
        }
    }
    if !buf.is_empty() {
        if !in_ltr {
            tokens.push(buf.chars().rev().collect());
        } else {
            tokens.push(buf);
        }
    }

    tokens.reverse();
    tokens.concat()
}

pub fn tr(lang: AppLanguage, en: &str, ar: &str) -> String {
    match lang {
        AppLanguage::English => en.to_string(),
        AppLanguage::Arabic => shape_arabic(ar),
    }
}

pub fn localize_status(lang: AppLanguage, raw: &str) -> String {
    if lang == AppLanguage::English {
        return raw.to_string();
    }
    let low = raw.to_lowercase();
    if raw == crate::browser_session::SESSION_NEEDED {
        return tr(lang, raw, "جلسة المتصفح مطلوبة؛ أرسل الرابط مجدداً من المتصفح");
    }
    if raw == crate::browser_session::SESSION_REDIRECT {
        return tr(lang, raw, "تعذّر متابعة إعادة التوجيه باستخدام جلسة المتصفح");
    }
    if raw == crate::engines::media::MEDIA_UNSUPPORTED {
        return tr(lang, raw, "لم يُعثر على وسائط قابلة للتحميل. جرّب رابط الفيديو أو الصوت نفسه");
    }
    if raw == crate::engines::media::MEDIA_SIGN_IN {
        return tr(lang, raw, "تتطلب الوسائط تسجيل الدخول في المتصفح");
    }
    if raw == crate::engines::media::MEDIA_DRM {
        return tr(lang, raw, "الوسائط محمية بإدارة الحقوق الرقمية (DRM)");
    }
    if raw == crate::browser_session::MEDIA_COOKIES_FAILED {
        return tr(lang, raw, "تعذّرت على yt-dlp قراءة ملفات تعريف الارتباط من المتصفح");
    }
    if raw == crate::network_settings::INVALID_NETWORK_SETTINGS {
        return tr(lang, raw, "إعدادات الخادم الوكيل أو وكيل المستخدم غير صالحة");
    }
    if raw == crate::network_settings::MEDIA_PROXY_FAILED {
        return tr(lang, raw, "توقف تحميل الوسائط مع إعدادات الخادم الوكيل الحالية");
    }
    if raw == crate::scheduler::SCHEDULE_WAIT {
        return tr(lang, crate::scheduler::SCHEDULE_WAIT, "في انتظار الموعد المجدول");
    }
    if raw == crate::link_refresh::EXPIRED_STATUS {
        return tr(lang, crate::link_refresh::EXPIRED_STATUS, "انتهت صلاحية الرابط؛ الجزء المحمّل محفوظ");
    }
    if low.starts_with("source file changed") {
        return tr(lang, raw, "تغيّر الملف في المصدر؛ الجزء المحمّل محفوظ");
    }
    if low.starts_with("failed to launch yt-dlp") && low.contains("program not found") {
        return shape_arabic("أداة تحميل الميديا yt-dlp غير موجودة.");
    }
    if low.starts_with("source unavailable") {
        return shape_arabic("الرابط غير متاح؛ الجزء الذي تم تحميله محفوظ.");
    }
    if low.starts_with("server rejected resume") || low.starts_with("invalid server resume") {
        return shape_arabic("السيرفر رفض استكمال التحميل؛ الجزء المحمّل محفوظ.");
    }
    if low.starts_with("server did not support resuming") {
        return shape_arabic("السيرفر لا يدعم الاستكمال؛ الجزء المحمّل محفوظ.");
    }
    if low.starts_with("queued") {
        return shape_arabic("في انتظار التحميل");
    }
    if low.starts_with("starting") {
        return shape_arabic("جاري البدء...");
    }
    if low.contains("fetching media") {
        return shape_arabic("جاري جلب بيانات الفيديو...");
    }
    if low.contains("connecting") {
        return shape_arabic("جاري الاتصال...");
    }
    if low.starts_with("finalizing media") {
        return shape_arabic("جاري تجهيز ملف الميديا...");
    }
    if low.contains("merging") {
        return shape_arabic("جاري الدمج والمعالجة بـ FFmpeg...");
    }
    if low.starts_with("completed") {
        return shape_arabic("اكتمل التحميل  •  تم الحفظ في المجلد");
    }
    if low.starts_with("paused") {
        return shape_arabic("متوقف مؤقتاً — اضغط استكمال للمتابعة");
    }
    if low.starts_with("resuming") {
        return shape_arabic("جاري الاستكمال من آخر نقطة...");
    }
    if low.starts_with("cancelled") {
        return shape_arabic("تم الإلغاء");
    }
    if low.starts_with("interrupted") || low.starts_with("disconnected") || low.starts_with("network lost") {
        return shape_arabic("انقطع الاتصال — اضغط استكمال عند عودة النت");
    }
    if low.contains("retrying") || low.contains("auto-resuming") {
        return shape_arabic("انقطع الاتصال — جاري إعادة المحاولة تلقائياً...");
    }
    raw.to_string()
}

pub fn localize_quality(lang: AppLanguage, q: &str) -> String {
    if lang == AppLanguage::Arabic && q == "Best Available" {
        return shape_arabic("أعلى جودة");
    }
    q.to_string()
}
