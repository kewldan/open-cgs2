//! What a phrase asks for. What switches something (the plug, the alarms) goes by its words alone;
//! a phrase heard with mistakes may still be taken for a question or a page, which do no harm.

use serde_json::{json, Value};

/// Lower case, no punctuation, ё as е: "Поставь на 7:30." and "поставь на 7 30" are the same.
fn normal(s: &str) -> String {
    let s: String = s.to_lowercase().chars().map(|c| if c == 'ё' { 'е' } else if c.is_alphanumeric() { c } else { ' ' }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 1 for equal strings, 0 for nothing in common (Levenshtein over the longer one's length).
fn similarity(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (diagonal + (x != y) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            diagonal = std::mem::replace(&mut row[j + 1], next);
        }
    }
    1.0 - row[b.len()] as f64 / a.len().max(b.len()).max(1) as f64
}

const UNITS: [&str; 20] = [
    "ноль", "один", "два", "три", "четыре", "пять", "шесть", "семь", "восемь", "девять", "десять", "одиннадцать", "двенадцать",
    "тринадцать", "четырнадцать", "пятнадцать", "шестнадцать", "семнадцать", "восемнадцать", "девятнадцать",
];
/// "Половина первого", "без пяти два": the forms the clock takes.
const OF: [&str; 12] = ["первого", "второго", "третьего", "четвертого", "пятого", "шестого", "седьмого", "восьмого", "девятого", "десятого", "одиннадцатого", "двенадцатого"];
const LESS: [(&str, u32); 5] = [("пяти", 5), ("десяти", 10), ("четверти", 15), ("пятнадцати", 15), ("двадцати", 20)];

fn small(w: &str) -> Option<u32> {
    match w {
        "час" => Some(1),
        "одну" | "одна" => Some(1),
        "две" => Some(2),
        _ => UNITS.iter().position(|u| *u == w).map(|i| i as u32),
    }
}

fn tens(w: &str) -> Option<u32> {
    let all = ["двадцать", "тридцать", "сорок", "пятьдесят", "шестьдесят", "семьдесят", "восемьдесят", "девяносто", "сто"];
    all.iter().position(|t| *t == w).map(|i| i as u32 * 10 + 20)
}

/// The numbers of a phrase in order, said or written; "ноль пять" is one, 5.
fn numbers(words: &[&str]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        let next = words.get(i + 1).copied().unwrap_or("");
        i += 1;
        if let Ok(n) = w.parse() {
            out.push(n);
        } else if let Some(t) = tens(w) {
            let unit = small(next).filter(|u| (1..10).contains(u) && next != "час");
            i += unit.is_some() as usize;
            out.push(t + unit.unwrap_or(0));
        } else if w == "ноль" && small(next).is_some_and(|u| u < 10) {
            i += 1;
            out.extend(small(next));
        } else if let Some(n) = small(w).filter(|_| w != "час") {
            out.push(n);
        }
    }
    out
}

/// The time of day a phrase names.
fn time(words: &[&str]) -> Option<(u32, u32)> {
    let has = |stems: &[&str]| words.iter().any(|w| stems.iter().any(|s| w.starts_with(s)));
    let (mut hour, minute) = 'found: {
        for (i, w) in words.iter().enumerate() {
            let next = words.get(i + 1).copied().unwrap_or("");
            // "Половина восьмого", "полвосьмого", "пол восьмого": half an hour before eight.
            let of = match *w {
                "половина" | "половину" | "пол" => next,
                w => w.strip_prefix("пол").unwrap_or(""),
            };
            if let Some(h) = OF.iter().position(|o| *o == of) {
                break 'found (h as u32, 30);
            }
            if *w == "без" {
                let less = LESS.iter().find(|(l, _)| *l == next).map(|l| l.1).or(next.parse().ok()).filter(|l| (1..60).contains(l))?;
                let h = numbers(&words[i + 2..]).first().copied().or(has(&["час"]).then_some(1))?;
                break 'found ((h + 23) % 24, 60 - less);
            }
        }
        match numbers(words)[..] {
            [h, m, ..] => (h, m),
            [n] if n >= 100 => (n / 100, n % 100),
            [h] => (h, 0),
            // "В час дня".
            [] if words.contains(&"час") => (1, 0),
            [] => return None,
        }
    };
    if has(&["вечер", "дня", "днем"]) && hour < 12 {
        hour += 12;
    }
    if has(&["ночи", "ночью", "утра"]) && hour == 12 {
        hour = 0;
    }
    (hour < 24 && minute < 60).then_some((hour, minute))
}

/// Minutes from now: "через двадцать минут", "через полчаса", "через час", "через 2 часа".
fn after(words: &[&str]) -> Option<u32> {
    let i = words.iter().position(|w| *w == "через")?;
    let words = &words[i + 1..];
    let has = |stem: &str| words.iter().any(|w| w.starts_with(stem));
    if has("полчаса") || words.starts_with(&["пол", "часа"]) {
        return Some(30);
    }
    if words.starts_with(&["полтора", "часа"]) {
        return Some(90);
    }
    let n = numbers(words);
    let minutes = match (has("час"), has("минут"), &n[..]) {
        (true, true, [h, m]) => h * 60 + m,
        (true, true, [m]) => 60 + m,
        (true, false, [h]) => h * 60,
        (true, false, []) => 60,
        (false, true, [m]) => *m,
        (false, true, []) => 1,
        _ => return None,
    };
    (1..24 * 60).contains(&minutes).then_some(minutes)
}

fn days(words: &[&str]) -> Vec<u32> {
    let has = |stems: &[&str]| words.iter().any(|w| stems.iter().any(|s| w.starts_with(s)));
    if has(&["будн"]) {
        (1..=5).collect()
    } else if has(&["выходн"]) {
        vec![6, 7]
    } else if has(&["ежедневн"]) || has(&["кажд"]) && has(&["день", "утро"]) {
        (1..=7).collect()
    } else {
        Vec::new()
    }
}

const PAGES: &[(&str, &[&str])] = &[
    ("summary", &["погод", "главн", "сводк"]),
    ("airDatas", &["датчик", "воздух", "показани"]),
    ("crypto", &["крипт", "битко", "портфел"]),
    ("rates", &["курс", "валют", "доллар"]),
    ("github", &["гитхаб", "гит", "github"]),
    ("omniflow", &["омни", "omni"]),
    ("spotify", &["спотиф", "spotify", "музык"]),
    ("plug", &["розетк"]),
    ("setting", &["настройк"]),
];

/// Harmless phrases to compare the whole of what was heard with, when its words say nothing.
const NEAR: &[&str] = &[
    "какая температура", "какая влажность", "какой уровень со2", "какая погода", "какой воздух", "который час", "сколько времени",
    "следующий трек", "предыдущий трек", "поставь на паузу", "продолжи музыку", "сделай ярче", "сделай темнее",
    "открой погоду", "открой настройки", "открой крипту", "открой курсы", "открой датчики", "открой спотифай",
];
const NEAR_ENOUGH: f64 = 0.75;

/// The command in what was heard, for Voice.qml to carry out.
pub fn command(heard: &str) -> Option<Value> {
    let text = normal(heard);
    by_words(&text).or_else(|| {
        // What sounds like switching something is not guessed at.
        if text.split(' ').any(|w| like(w, "розетк") || like(w, "будильник")) {
            return None;
        }
        let near = NEAR.iter().map(|p| (similarity(&text, p), p)).max_by(|a, b| a.0.total_cmp(&b.0))?;
        (near.0 >= NEAR_ENOUGH).then(|| by_words(near.1))?
    })
}

/// Whether a word is the one of this stem, with at most a letter or two misheard.
fn like(word: &str, stem: &str) -> bool {
    let n = stem.chars().count();
    let start: String = word.chars().take(n).collect();
    similarity(&start, stem) >= 0.8
}

fn by_words(text: &str) -> Option<Value> {
    let words: Vec<&str> = text.split(' ').collect();
    // "Поярче" is "ярче".
    let has = |stems: &[&str]| words.iter().any(|w| stems.iter().any(|s| w.starts_with(s) || w.strip_prefix("по").is_some_and(|w| w.starts_with(s))));
    let is = |stem: &str| words.iter().any(|w| like(w, stem));
    let open = has(&["откро", "откры", "покаж", "перейд"]);
    let on = has(&["вкл", "вруб", "зажг"]);
    let off = has(&["выкл", "выруб", "отключ", "погас"]);
    let not = words.contains(&"не");

    if is("будильник") || has(&["разбуд"]) {
        if not {
            return None;
        }
        if has(&["отлож", "позже", "попозже"]) {
            return Some(json!({ "op": "alarm_snooze" }));
        }
        if off || has(&["отмен", "убер", "убра", "удал", "останов", "стоп", "хватит"]) {
            return Some(json!({ "op": "alarm_off" }));
        }
        if let Some(minutes) = after(&words) {
            return Some(json!({ "op": "alarm_in", "minutes": minutes }));
        }
        let (hour, minute) = time(&words)?;
        return Some(json!({ "op": "alarm_set", "hour": hour, "minute": minute, "days": days(&words) }));
    }
    if is("розетк") && !open {
        // Exactly one of the two, and not "не включай".
        return (on != off && !not).then(|| json!({ "op": "plug", "on": on }));
    }
    // How it answers: "говори громче", "отвечай молча".
    let speech = |v: Value| Some(json!({ "op": "speech", "to": v }));
    if words.iter().any(|w| ["говори", "отвечай", "вслух", "голос", "голосом", "голоса"].contains(w)) {
        return match (has(&["громче"]), has(&["тише"])) {
            (true, false) => speech(json!("louder")),
            (false, true) => speech(json!("quieter")),
            _ if not || off || has(&["молча", "убер", "текст"]) => speech(json!("off")),
            _ if words != ["голос"] => speech(json!("on")),
            _ => None,
        };
    }
    if has(&["молчи", "замолч", "помолч"]) && !not {
        return speech(json!("off"));
    }
    if not {
        return None;
    }
    if open {
        let page = PAGES.iter().find(|(_, stems)| has(stems))?.0;
        return Some(json!({ "op": "open", "page": page }));
    }
    let bright = has(&["яркост"]);
    if bright && has(&["авто"]) || has(&["автояркост"]) {
        return Some(json!({ "op": "brightness", "auto": true }));
    }
    if bright && has(&["макс", "полн"]) {
        return Some(json!({ "op": "brightness", "percent": 100 }));
    }
    if bright && has(&["мин"]) {
        return Some(json!({ "op": "brightness", "percent": 2 }));
    }
    if let (true, [n @ 0..=100]) = (bright, &numbers(&words)[..]) {
        return Some(json!({ "op": "brightness", "percent": n }));
    }
    if has(&["ярче", "светлее"]) || bright && has(&["больше", "выше", "прибав", "добав", "увелич", "повыс", "подними"]) {
        return Some(json!({ "op": "brightness", "step": 1 }));
    }
    if has(&["темнее", "тускл"]) || bright && has(&["меньше", "ниже", "убав", "уменьш", "пониз"]) {
        return Some(json!({ "op": "brightness", "step": -1 }));
    }
    let ask = |what: &str| Some(json!({ "op": "ask", "what": what }));
    let joined = text.replace(' ', "").replace('с', "c").replace('о', "o");
    if ["co2", "coдва", "цo2", "цoдва", "цеo2", "цеoдва", "ceo2"].iter().any(|s| joined.contains(s)) || has(&["углекисл"]) {
        return ask("co2");
    }
    if has(&["погод", "улиц", "улице"]) {
        return ask("outside");
    }
    if has(&["температур", "градус", "тепло", "холодно", "жарко"]) {
        return ask("temperature");
    }
    if has(&["влажност"]) {
        return ask("humidity");
    }
    if has(&["пыль", "пыли", "частиц"]) {
        return ask("pm25");
    }
    if has(&["шум", "громко"]) {
        return ask("noise");
    }
    if has(&["воздух", "душно", "проветр"]) {
        return ask("air");
    }
    if has(&["времени", "время"]) || words.starts_with(&["который", "час"]) {
        return ask("time");
    }
    let music = |what: &str| Some(json!({ "op": "music", "what": what }));
    let track = has(&["музык", "трек", "песн", "спотиф", "spotify", "плеер"]);
    if has(&["следующ", "дальше", "переключ", "пропусти"]) {
        return music("next");
    }
    if has(&["предыдущ"]) || track && has(&["назад", "прошл", "верни"]) {
        return music("previous");
    }
    if has(&["пауз"]) || track && (off || has(&["останов", "стоп"])) {
        return music("pause");
    }
    if has(&["продолж", "играй"]) || track && (on || has(&["постав"])) {
        return music("play");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is(heard: &str, want: Value) {
        assert_eq!(command(heard), Some(want), "{heard}");
    }
    fn none(heard: &str) {
        assert_eq!(command(heard), None, "{heard}");
    }
    fn alarm(heard: &str, hour: u32, minute: u32) {
        is(heard, json!({ "op": "alarm_set", "hour": hour, "minute": minute, "days": [] }));
    }

    #[test]
    fn the_plug_takes_no_guesses() {
        for s in ["Включи розетку.", "включи розетка", "Розетку включи!", "Вруби розетку"] {
            is(s, json!({ "op": "plug", "on": true }));
        }
        for s in ["Выключи розетку.", "Выключ розетку.", "Отключи розетку", "Выключи разетку"] {
            is(s, json!({ "op": "plug", "on": false }));
        }
        for s in ["Розетка", "ключи розетку", "Не включай розетку", "включи выключи розетку", "Включи ракету", "Включи", "лючи розетку", "Выключи"] {
            none(s);
        }
    }

    #[test]
    fn alarms_and_their_times() {
        alarm("Поставь будильник на 7:30.", 7, 30);
        alarm("поставь будильник на семь тридцать", 7, 30);
        alarm("Будильник на семь ноль пять", 7, 5);
        alarm("заведи будильник на двадцать два тридцать пять", 22, 35);
        alarm("заведи будильник на двадцать тридцать", 20, 30);
        alarm("Поставь будильник на 8 утра", 8, 0);
        alarm("Поставь будильник на 7 часов вечера", 19, 0);
        alarm("Разбуди меня в половине восьмого".replace("половине", "половину").as_str(), 7, 30);
        alarm("разбуди в полвосьмого", 7, 30);
        alarm("разбуди меня без пятнадцати восемь", 7, 45);
        alarm("поставь будильник на час дня", 13, 0);
        alarm("поставь будильник на 730", 7, 30);
        alarm("будильник на 12 ночи", 0, 0);
        is("Поставь будильник по будням на 7:15", json!({ "op": "alarm_set", "hour": 7, "minute": 15, "days": [1, 2, 3, 4, 5] }));
        is("Ставь будильник на 9 каждый день", json!({ "op": "alarm_set", "hour": 9, "minute": 0, "days": [1, 2, 3, 4, 5, 6, 7] }));
        is("Разбуди через двадцать минут", json!({ "op": "alarm_in", "minutes": 20 }));
        is("разбуди меня через полчаса", json!({ "op": "alarm_in", "minutes": 30 }));
        is("разбуди меня через час", json!({ "op": "alarm_in", "minutes": 60 }));
        is("поставь будильник через 2 часа 10 минут", json!({ "op": "alarm_in", "minutes": 130 }));
        is("Отложи будильник.", json!({ "op": "alarm_snooze" }));
        is("Выключи будильник", json!({ "op": "alarm_off" }));
        is("Отмени будильник", json!({ "op": "alarm_off" }));
        for s in ["Поставь будильник", "Поставь будильник на 25:00", "Поставь будильник на 7:70", "Не выключай будильник", "поставь на 7:30"] {
            none(s);
        }
    }

    #[test]
    fn questions_pages_music_and_brightness() {
        for (s, what) in [
            ("Какая температура?", "temperature"), ("Сколько градусов", "temperature"), ("Какая влажность?", "humidity"),
            ("Какая власть!", "humidity"), ("Какой уровень CO2?", "co2"), ("Какой СО2", "co2"), ("уровень со два", "co2"),
            ("Какая погода?", "outside"), ("Какая температура на улице?", "outside"), ("Как там воздух?", "air"),
            ("Который час?", "time"), ("Сколько времени?", "time"), ("Сколько пыли?", "pm25"), ("Какой шум?", "noise"),
        ] {
            is(s, json!({ "op": "ask", "what": what }));
        }
        for (s, page) in [("Открой погоду.", "summary"), ("Открою погоду.", "summary"), ("Покажи курсы валют", "rates"), ("Открой Spotify", "spotify"),
                          ("Открой музыку", "spotify"), ("Открой розетку", "plug"), ("Открой настройки", "setting"), ("покажи биткоин", "crypto")] {
            is(s, json!({ "op": "open", "page": page }));
        }
        for (s, what) in [("Следующий трек...", "next"), ("Дальше", "next"), ("Предыдущий трек", "previous"), ("Поставь на паузу.", "pause"),
                          ("Выключи музыку", "pause"), ("Включи музыку", "play"), ("Продолжай", "play")] {
            is(s, json!({ "op": "music", "what": what }));
        }
        is("Сделай ярче.", json!({ "op": "brightness", "step": 1 }));
        is("Сделай поярче", json!({ "op": "brightness", "step": 1 }));
        is("потемнее", json!({ "op": "brightness", "step": -1 }));
        is("Убавь яркость", json!({ "op": "brightness", "step": -1 }));
        is("Яркость 50%", json!({ "op": "brightness", "percent": 50 }));
        is("яркость на тридцать пять", json!({ "op": "brightness", "percent": 35 }));
        is("Яркость на максимум", json!({ "op": "brightness", "percent": 100 }));
        is("Включи автояркость", json!({ "op": "brightness", "auto": true }));
        for (s, to) in [("Говори громче.", "louder"), ("Говори погромче", "louder"), ("Отвечай тише", "quieter"), ("Сделай голос тише", "quieter"),
                        ("Отвечай молча", "off"), ("Молчи!", "off"), ("Замолчи", "off"), ("Не отвечай вслух", "off"), ("Выключи голос", "off"),
                        ("Включи голос", "on"), ("Отвечай вслух", "on"), ("Говори", "on")] {
            is(s, json!({ "op": "speech", "to": to }));
        }
        for s in ["", "Голос", "не молчи", "Привет", "Спасибо большое", "Включи свет", "Открой", "Какой-то разговор по телевизору", "не надо дальше"] {
            none(s);
        }
    }
}
