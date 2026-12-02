use std::{cell::RefCell, collections::HashMap};

use eframe::egui;
use unicode_bidi::{bidi_class, BidiClass, BidiInfo, Level};
use unicode_segmentation::UnicodeSegmentation;

use crate::models::AppLanguage;

pub fn install_arabic_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    const EMBEDDED_FONT: &[u8] = include_bytes!("../../assets/arabic_font.ttf");
    fonts.font_data.insert(
        "ibm_plex_arabic".to_owned(),
        egui::FontData::from_static(EMBEDDED_FONT),
    );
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
    forms(c)
        .map(|(_, _, init, _)| init.is_some())
        .unwrap_or(false)
}

pub fn shape_arabic(input: &str) -> String {
    if !input.chars().any(is_arabic) {
        return input.to_string();
    }

    let chars: Vec<char> = input.chars().collect();
    let mut logical = String::with_capacity(input.len());
    let mut previous = None;
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if bidi_class(ch) == BidiClass::NSM {
            logical.push(ch);
            i += 1;
            continue;
        }
        let next_index =
            (i + 1..chars.len()).find(|&index| bidi_class(chars[index]) != BidiClass::NSM);
        let next = next_index.map(|index| chars[index]);
        let joined_before = previous.is_some_and(connects_left);
        if ch == 'ل' {
            let ligature = match next {
                Some('ا') => Some(('ﻻ', 'ﻼ')),
                Some('أ') => Some(('ﻷ', 'ﻸ')),
                Some('إ') => Some(('ﻹ', 'ﻺ')),
                Some('آ') => Some(('ﻵ', 'ﻶ')),
                _ => None,
            };
            if let (Some((isolated, final_form)), Some(next_index)) = (ligature, next_index) {
                logical.push(if joined_before { final_form } else { isolated });
                logical.extend(chars[i + 1..next_index].iter().copied());
                previous = next;
                i = next_index + 1;
                continue;
            }
        }
        let glyph = forms(ch).map_or(ch, |(isolated, final_form, initial, medial)| {
            match (joined_before, next.and_then(forms).is_some()) {
                (true, true) => medial.unwrap_or(final_form),
                (true, false) => final_form,
                (false, true) => initial.unwrap_or(isolated),
                (false, false) => isolated,
            }
        });
        logical.push(glyph);
        previous = Some(ch);
        i += 1;
    }

    let bidi = BidiInfo::new(&logical, Some(Level::rtl()));
    let mut visual = String::with_capacity(logical.len());
    for paragraph in &bidi.paragraphs {
        let line = logical[paragraph.range.clone()].trim_end_matches(['\r', '\n']);
        let end = paragraph.range.start + line.len();
        if line.is_empty() {
            visual.push_str(&logical[paragraph.range.clone()]);
            continue;
        }
        let (levels, runs) = bidi.visual_runs(paragraph, paragraph.range.start..end);
        for run in runs {
            if levels[run.start].is_rtl() {
                for cluster in logical[run].graphemes(true).rev() {
                    visual.extend(cluster.chars().map(|letter| match letter {
                        '(' => ')',
                        ')' => '(',
                        '[' => ']',
                        ']' => '[',
                        '{' => '}',
                        '}' => '{',
                        _ => letter,
                    }));
                }
            } else {
                visual.push_str(&logical[run]);
            }
        }
        visual.push_str(&logical[end..paragraph.range.end]);
    }
    visual
}

thread_local! {
    static SHAPED: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

/// `shape_arabic` with a small per-thread cache: the UI re-renders the same labels
/// every frame, and shaping + bidi reordering is the expensive part.
fn shape_arabic_cached(input: &str) -> String {
    SHAPED.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(shaped) = cache.get(input) {
            return shaped.clone();
        }
        if cache.len() >= 4096 {
            cache.clear();
        }
        let shaped = shape_arabic(input);
        cache.insert(input.to_owned(), shaped.clone());
        shaped
    })
}

pub fn tr(lang: AppLanguage, en: &str, ar: &str) -> String {
    match lang {
        AppLanguage::English => en.to_string(),
        AppLanguage::Arabic => shape_arabic_cached(ar),
    }
}

pub fn browser_label(lang: AppLanguage, name: &str) -> String {
    tr(lang, name, arabic_browser_name(name))
}

pub fn arabic_browser_name(name: &str) -> &'static str {
    match name {
        "Google Chrome" | "Chrome" => "جوجل كروم",
        "Microsoft Edge" | "Edge" => "مايكروسوفت إيدج",
        "Brave" => "بريف",
        "Firefox" => "فايرفوكس",
        _ => "المتصفح",
    }
}

pub fn localize_status(lang: AppLanguage, raw: &str) -> String {
    if lang == AppLanguage::English {
        return raw.to_string();
    }
    let low = raw.to_lowercase();
    if raw == crate::browser_session::SESSION_NEEDED {
        return tr(
            lang,
            raw,
            "جلسة المتصفح مطلوبة؛ أرسل الرابط مجدداً من المتصفح",
        );
    }
    if raw == crate::browser_session::SESSION_REDIRECT {
        return tr(lang, raw, "تعذّر متابعة إعادة التوجيه باستخدام جلسة المتصفح");
    }
    if raw == crate::engines::media::MEDIA_UNSUPPORTED {
        return tr(
            lang,
            raw,
            "لم يُعثر على وسائط قابلة للتحميل. جرّب رابط الفيديو أو الصوت نفسه",
        );
    }
    if raw == crate::engines::media::MEDIA_SIGN_IN {
        return tr(lang, raw, "تتطلب الوسائط تسجيل الدخول في المتصفح");
    }
    if raw == crate::engines::media::MEDIA_DRM {
        return tr(lang, raw, "الوسائط محمية بنظام إدارة الحقوق الرقمية");
    }
    if raw == crate::browser_session::MEDIA_COOKIES_FAILED {
        return tr(
            lang,
            raw,
            "تعذّر على أداة تنزيل الوسائط قراءة ملفات تعريف الارتباط من المتصفح",
        );
    }
    if raw == crate::network_settings::INVALID_NETWORK_SETTINGS {
        return tr(
            lang,
            raw,
            "إعدادات الخادم الوكيل أو وكيل المستخدم غير صالحة",
        );
    }
    if raw == crate::network_settings::MEDIA_PROXY_FAILED {
        return tr(
            lang,
            raw,
            "توقف تحميل الوسائط مع إعدادات الخادم الوكيل الحالية",
        );
    }
    if raw == crate::scheduler::SCHEDULE_WAIT {
        return tr(
            lang,
            crate::scheduler::SCHEDULE_WAIT,
            "في انتظار الموعد المجدول",
        );
    }
    if raw == crate::link_refresh::EXPIRED_STATUS {
        return tr(
            lang,
            crate::link_refresh::EXPIRED_STATUS,
            "انتهت صلاحية الرابط؛ الجزء المحمّل محفوظ",
        );
    }
    if low.starts_with("source file changed") {
        return tr(lang, raw, "تغيّر الملف في المصدر؛ الجزء المحمّل محفوظ");
    }
    if low.starts_with("failed to launch yt-dlp") && low.contains("program not found") {
        return shape_arabic("أداة تنزيل الوسائط غير موجودة.");
    }
    if low.starts_with("source unavailable") {
        return shape_arabic("الرابط غير متاح؛ الجزء الذي تم تحميله محفوظ.");
    }
    if low.starts_with("server rejected resume") || low.starts_with("invalid server resume") {
        return shape_arabic("الخادم رفض استكمال التحميل؛ الجزء المحمّل محفوظ.");
    }
    if low.starts_with("server did not support resuming") {
        return shape_arabic("الخادم لا يدعم الاستكمال؛ الجزء المحمّل محفوظ.");
    }
    if low.starts_with("queued") {
        return shape_arabic("في انتظار التحميل");
    }
    if low.starts_with("starting") {
        return shape_arabic("جارٍ بدء التحميل…");
    }
    if low == "preparing media tools..." {
        return shape_arabic("جارٍ تجهيز أدوات الوسائط…");
    }
    if low == "could not prepare media tools" {
        return shape_arabic("تعذّر تجهيز أدوات الوسائط.");
    }
    if low.contains("fetching media") {
        return shape_arabic("جارٍ جلب معلومات الوسائط…");
    }
    if low.contains("connecting") {
        return shape_arabic("جارٍ الاتصال…");
    }
    if low.starts_with("finalizing media") {
        return shape_arabic("جارٍ تجهيز ملف الوسائط…");
    }
    if low.contains("merging") {
        return shape_arabic("جارٍ دمج الملف ومعالجته…");
    }
    if low.starts_with("completed") {
        return shape_arabic("اكتمل التحميل وحُفظ الملف");
    }
    if low.starts_with("paused") {
        return shape_arabic("التحميل متوقف مؤقتًا. اختر «استئناف» للمتابعة.");
    }
    if low.starts_with("resuming") {
        return shape_arabic("جارٍ استئناف التحميل…");
    }
    if low.starts_with("cancelled") {
        return shape_arabic("تم الإلغاء");
    }
    if low.starts_with("interrupted")
        || low.starts_with("disconnected")
        || low.starts_with("network lost")
    {
        return shape_arabic("انقطع الاتصال. اختر «استئناف» بعد عودة الإنترنت.");
    }
    if low.contains("retrying") || low.contains("auto-resuming") {
        return shape_arabic("انقطع الاتصال. جارٍ إعادة المحاولة تلقائيًا…");
    }
    raw.to_string()
}

pub fn localize_quality(lang: AppLanguage, quality: &str) -> String {
    if lang != AppLanguage::Arabic {
        return quality.to_owned();
    }
    if quality == "Best Available" {
        return shape_arabic("أعلى جودة متاحة");
    }
    if let Some((width, height)) = quality.strip_prefix("Exact ").and_then(|size| size.split_once('x')) {
        return shape_arabic(&format!("{} × {} بكسل", width, height));
    }
    let tier = quality.strip_prefix("Tier ").unwrap_or(quality);
    if let Some((height, _)) = tier.split_once('p') {
        if height.parse::<u32>().is_ok() {
            return shape_arabic(&format!("{} بكسل", height));
        }
    }
    quality.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_mixed_text_and_arabic_joining_marks() {
        let shaped = shape_arabic("جارٍ تنزيل AD-DM (12.5 MB) بنسبة ١٢٪");
        assert!(shaped.contains("AD-DM (12.5 MB)"));
        assert!(shaped.contains("١٢"));
        assert!(shape_arabic("بِب").contains("ﺑِ"));
        assert_eq!(shape_arabic("Hello (file.zip)"), "Hello (file.zip)");
        assert_eq!(shape_arabic("مرحبا\n\nنص").lines().count(), 3);
    }
}
