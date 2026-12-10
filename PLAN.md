# GodEye — список источников и план разработки

## Решения (зафиксированы)

- Стек: **Rust** (tokio + reqwest), установлен rustup 1.100.1.
- Интерфейс: **Telegram-бот** (ядро OSINT — отдельная библиотека, сайт/CLI можно добавить позже).
- Доступ к сайтам: **только открытые данные без входа в аккаунты**.
- Платные источники: **удалены из реестра и каталога**, остались только бесплатные.
- Биометрия: **только локальная сверка** найденных аватаров с эталонным фото, присланным оператором. Глобальный поиск по лицу не реализуется.
- Tor/onion: включается как медленный best-effort источник.
- Хранение результатов: **отсутствует**, отчёт живёт только в памяти запроса.
- Legal basis: расследования / комплаенс. Пароли и приватные данные не собираются.

Обозначения в списке: **[Л]** — нужен вход в аккаунт, **[T]** — только через Tor. Источники с платным ключом удалены; всё остальное доступно анонимно и бесплатно.

---

## 1. Единый список источников

### 1.1 Поисковики и архивы
Google, Bing, Yandex, DuckDuckGo, Brave, Yahoo, AOL, Mojeek, Startpage, Qwant, Ecosia, Swisscows, Baidu, Naver, Seznam, Sogou, Yep, Marginalia, Exalead, Lycos, Ask, Goodsearch, Instya, You.com, Perplexity, Common Crawl Index, Wayback Machine + CDX API, archive.today, Memento Aggregator, Google Books, HathiTrust.

### 1.2 Расширенный поиск (dorking) и CSE
Google Hacking Database (GHDB / Exploit-DB), Google Advanced Search, Bing Advanced Search, Yandex Advanced Search, isearchfrom.com, 2lingual.com, searchall.net, biznar.com, Telegago CSE, CSE по соцсетям (Pogoda), CSE по судам (Pogoda), OSINT CSE List, операторы `site:` / `inurl:` / `filetype:` / `"точная фраза"`.

### 1.3 Никнеймы и логины
Sherlock, Maigret (2300+ сайтов), WhatsMyName (700+ датасет), Namechk, Namecheckr, KnowEm, CheckUsernames, UserSearch, Social Scan, Blackbird, gosearch, user-scanner, Profil3r, SearchPOF, AccountAnalysis, Holehe, Maigret MCP, OSINT Tools MCP.

### 1.4 Email
Gravatar (MD5-хэш почты → аватар), Holehe, GHunt **[Л]**, Email2Phone, email2phonenumber, last4mailbot, Trumail, EmailRep, NeverBounce, ZeroBounce, MillionVerifier, Have I Been Pwned, OSINTLeak, Pastebin, Ghostbin, Rentry, JustPaste.it, Hastebin, GitHub Gists, GitLab snippets.

### 1.5 Телефоны
PhoneInfoga, Truecaller, Hiya, WhoCallsMe, NumberingPlan, spravkaru.net, i.spravkaru.net, spravochnik109.link, numberway.com, doska-org.ru, HLR-проверка (smsc.ru/testhlr), GetContact, Numbuster, Smart_SearchBot, get_kontakt_bot, numberPhoneBot, zytely.rosfirm.info, Reveng.ee, проверка регистрации в WhatsApp / Telegram / Viber / Signal, MNP / оператор / регион по префиксу.

### 1.6 Соцсети и мессенджеры
- **Telegram:** @userinfobot, TGStat **[Л]**, Telemetr **[Л]**, t.me/s, tgfind.org, Telegram-OSINT (GitHub), TG-Parser, web.archive Telegram collection, публичные каналы и чаты, история ника.
- **VK:** VK API (поиск по телефону), 220vk, vk.city4me, vkdia, yasiv.com/vk, regvk.com (дата регистрации), VkHistoryRobot, vk-express, vk-photo.xyz, searchlikes.ru, VKAnalysis, скрытые друзья, устройства и логины **[Л]**, упоминания.
- **Остальные:** OK.ru, Instagram / Instaloader **[Л]**, Facebook + Meta Ad Library, X / Twitter (twint, Advanced Search, OneMillionTweetMap, Trends24, Foller.me), LinkedIn **[Л]**, YouTube (Arcmira — транскрипты), TikTok, Reddit (old.reddit JSON), Quora, Stack Exchange API, Hacker News Algolia API, Discord, Twitch, Steam, Spotify, SoundCloud, Last.fm, Goodreads, Letterboxd, IMDb, MyAnimeList, Strava, Garmin Connect, Komoot, Wikiloc, AllTrails, Foursquare/Swarm, TripAdvisor, Airbnb, Couchsurfing, WhatsApp, Viber, Signal, WeChat, Line, KakaoTalk, Skype, Snapchat, сайты знакомств.

### 1.7 Фото, видео, биометрия
Yandex Images, Google Lens, TinEye, Bing Visual Search, SauceNAO, IQDB, Ascii2D, Trace.moe, Copyseeker, Reversely, ImageRaider, CamFind, ExifTool, exifdata.com, Jeffrey's Exif Viewer, XMP / IPTC, локальная сверка ArcFace / InsightFace / DeepFace, извлечение кадров, speech-to-text.

### 1.8 Геолокация и карты
OpenStreetMap / Overpass, Google Maps, Yandex Maps, 2GIS, Wikimapia, Mapillary, KartaView, Flickr geotags, Panoramio archive, EXIF GPS, маршруты Strava / Garmin, photo-map.ru, ПКК Росреестра, NOAA, Weather Underground, timeanddate, анализ солнца и теней, префикс номера.

### 1.9 Реестры и госданные РФ
ЕГРЮЛ / ЕГРИП (egrul.nalog.ru), проверка ИНН физлица, ФНС задолженность, Федресурс (банкротства), ФССП (исполнительные производства), реестр залогов, ГАС «Правосудие», sudact.ru, kad.arbitr.ru, судебныерешения.рф, Reputation.su, мировые суды Москвы и СПб, ГУВМ МВД (проверка паспорта), ГИБДД check/driver, Рособрнадзор (дипломы), Росреестр / ЕГРН, ФНП (нотариат), ЦБ РФ, ФАС, Роскомнадзор, ЦИК, декларации, data.gov.ru, open data Минфина / Казначейства / МВД / Минкульта / Минздрава / Минобра / Минспорта / Минтранса / Минэнерго, порталы Москвы и СПб, ЗаЧестныйБизнес, DataNewton, Reputation.ru, Companium, Checko, List-Org, Audit-IT, Картотека Коммерсанта, RUPEP.org, OpenSanctions.

### 1.10 Реестры и госданные мира
OpenCorporates, Companies House UK, SEC EDGAR, PACER / RECAP / CourtListener, Justia, FindLaw, property assessor, UK Land Registry, voter records, Zillow, записи о рождении / смерти / браке / наследстве, лиены и UCC, Google Patents / USPTO / Espacenet, товарные знаки USPTO / WIPO, FINRA BrokerCheck, медицинские и юридические лицензии, FAA, ICIJ Offshore Leaks / Pandora Papers / Paradise Papers, WikiLeaks, санкции OFAC SDN / EU / UK / UN, Interpol и FBI wanted, реестры сексуальных преступников, PEP-базы.

### 1.11 Утечки и даркнет
Have I Been Pwned, Intelligence X, DeHashed, OSINTLeak, LeakCheck, Snusbase, Leakosint, дампы RaidForums и Collection #1-N, stealer-логи, combo-листы, Pastebin / Ghostbin / Rentry / Hastebin, каталог Telegram-ботов AllOSINTrobot, Himera Search, Reveng.ee, Ahmia **[T]**, Torch **[T]**, onion-поиск **[T]**.

### 1.12 Технический OSINT
WHOIS / RDAP (ICANN, ARIN, RIPE, APNIC), SecurityTrails, DNSDB, ViewDNS, DNSdumpster, Subfinder, Amass, theHarvester, Subdomain Center, crt.sh, Cert Spotter / CT-логи, Shodan, Censys, ZoomEye, FOFA, BinaryEdge, Netlas, Shodan favicon hash, VirusTotal, URLScan.io, AbuseIPDB, GreyNoise, AlienVault OTX / MISP, ThreatFox, MalwareBazaar, PhishTank, OpenPhish, MaxMind / ipinfo / ip-api, RIPEstat, BGPView, Hurricane Electric, Robtex, Google Analytics ID / GTM / Facebook Pixel / AdSense ID, Bellingcat Wayback Google Analytics, ретро-DNS.

### 1.13 Код и разработка
GitHub Code Search, GitHub Dorks, Gitleaks, TruffleHog, Sourcegraph, GitLab, Bitbucket, Gitee, npm / PyPI / crates.io / Docker Hub, Stack Overflow, HackerOne / Bugcrowd, Kaggle, Codeforces / LeetCode / Topcoder / HackerRank, Behance / Dribbble / ArtStation / DeviantArt.

### 1.14 Финансы и крипта
Etherscan, BscScan, Polygonscan, Blockchair, Blockchain.com, Solscan, TronScan, WalletExplorer, Bitcoin Whos Who, ENS / .eth, Unstoppable Domains, TON DNS, OpenSea / Magic Eden, Patreon / Ko-fi / Boosty / DonationAlerts / Streamlabs / GoFundMe / PayPal.me / CashApp / Venmo, утечки KYC бирж.

### 1.15 Академия и работа
ORCID, Google Scholar, Scopus, Web of Science, PubMed, arXiv, ResearchGate, Academia.edu, Crossref, Semantic Scholar, OpenAlex, IEEE / Springer / DOI, VIAF / ISNI / GND / WorldCat / Library of Congress, HH.ru / SuperJob / Indeed / Glassdoor / Monster, сайты резюме, реестры лицензий.

### 1.16 Новости и медиа
Google News, Yandex News, GDELT, NewsAPI, Event Registry, MediaCloud, Medialogia, упоминания в Telegram и VK.

### 1.17 Мета-каталоги и фреймворки (источники инструментов)
OSINT Framework, awesome-osint (jivoi), awesome-osint (Lissy93), awesome-osint (TraceLabs), awesome-osint-repos, osint-ru (Realmec21), OSINT-Tools-Russia (paulpogoda), OSINT TOOLS (Hacker Basement), solkogan/osinto, Russia OSINT (167 источников), Maltego, SpiderFoot, Recon-ng, theHarvester, Consensus OSINT, Mr.Holmes, Flowsint, OpenOSINT, OSINT Toolbox MCP, OSINT Tools MCP, soxoj/awesome-osint-mcp-servers.

---

## 2. План разработки

### 2.1 Архитектура

```
GodEye/
  Cargo.toml
  .env.example
  README.md
  src/
    main.rs                # Telegram long polling, команды, отправка отчёта
    lib.rs
    config.rs              # env-конфиг, whitelist чатов, флаги
    models.rs              # Seed, Finding, Candidate, Report (serde)
    normalize.rs           # телефон / email / ник / хэш аватара
    sources.rs             # загрузка sources.yaml, skip_reason
    engine.rs              # JoinSet + Semaphore, сбор finding'ов
    correlator.rs          # union-find по идентификаторам + confidence
    report.rs              # Markdown, JSON, PNG-граф (plotters)
    sources.yaml           # реестр источников
    collectors/
      mod.rs               # dispatch по имени коллектора
      base.rs              # HTTP fetch/retry, dorking,парсинг ссылок
      username.rs
      search.rs
      phone.rs
      email.rs
      telegram.rs
      social.rs
      records.rs
      image.rs
      leaks.rs
      infra.rs
  tests/basic.rs
```

### 2.2 Модель данных (только в памяти)

- **Seed**: `type` (phone | tg | email | name | photo), `value`, нормализованное значение.
- **Finding**: `source_id`, `platform`, `url`, `query`, извлечённые идентификаторы (телефон/email/ник/имя/город/хэш аватара), `snippet`, `confidence` (0..1), `collected_at`, `note` (почему не проверено).
- **Candidate**: слитые findings с оценкой уверенности и помеченными конфликтами.
- **Report**: JSON + Markdown + PNG-граф, время, покрытие, список непроверенных источников.

### 2.3 Поток выполнения

1. Пользователь шлёт `/scan` и сиды (текстом) + при желании эталонное фото.
2. Нормализация сидов ( phonenumbers, lowercase, sha256 аватара через Pillow ).
3. Движок читает `sources.yaml`, запускает доступные коллекторы параллельно (`gather` + `Semaphore(5–10)`), каждый с таймаутом; ошибка одного не прерывает остальные.
4. Коррелятор строит граф по общим идентификаторам и сливает в кандидатов; confidence растёт от числа независимых совпадений.
5. При наличии эталона — локальная face-сверка найденных аватаров.
6. Отчёт: аккаунты, контакты, локации, реестры, утечки, граф связей, confidence, источники и URL, явный список «не проверено: нет ключа / нужен логин / Tor недоступен».
7. Бот отправляет Markdown-отчёт, JSON-документ и PNG с графом. `/purge` очищает память.

### 2.4 Приоритет коллекторов

1. `username` — кросс-сайты (Sherlock/Maigret/WhatsMyName).
2. `phone` — публичные справочники, оператор, мессенджеры.
3. `email` — Gravatar, Holehe, публичные breach-индексы.
4. `search` — dorking по поисковикам, Wayback, CSE.
5. `telegram` + `social` — публичные профили и каналы.
6. `records` — реестры РФ и мира.
7. `image` — обратный поиск, EXIF, face-сверка.
8. `leaks` + `infra` — утечки, Tor best-effort, WHOIS/DNS/CT.

### 2.5 Честные ограничения

- Бесплатные открытые источники без логина дают примерно **30–50%** реальных аккаунтов.
- Аккаунты без пересекающихся идентификаторов не находятся в принципе.
- Источники с **[Л]/[T]** показываются в отчёте как непроверенные, а не как «чисто».
- Биометрия не ищет человека по лицу во всём интернете — она только подтверждает, что найденный аватар принадлежит тому же человеку.

### 2.6 Этапы

- **Этап 1.** Каркас: `Cargo.toml`, `config.rs`, `models.rs`, `normalize.rs`, `sources.yaml`, `.env.example`, `README.md`.
- **Этап 2.** Движок: `engine.rs` (JoinSet + Semaphore), `correlator.rs`, `report.rs` + PNG-граф.
- **Этап 3.** Коллекторы по приоритету из 2.4, каждый за флагом в `sources.yaml`.
- **Этап 4.** Бот: long polling Telegram Bot API, `/scan`, загрузка эталона, отправка отчёта, whitelist, `/purge`.
- **Этап 5.** Тесты: `tests/basic.rs` — нормализация, корреляция, реестр источников.
- **Этап 6.** Проверка: `cargo test`, `cargo fmt --check`, `cargo clippy -- -D warnings`.

### 2.7 Проверка качества

После каждого этапа: перечитать изменённые файлы; для кода — `cargo test`, `cargo fmt --check`, `cargo clippy -- -D warnings`; для MD/конфигов — визуальная сверка с этим планом. Итог: отчёт содержит реальные ссылки и confidence, а не выдуманные данные.

## 3. Проверка полноты и связывания (выполнено)

- Аудит выявил, что реестр источников использовался только как список пропусков: добавлен `collectors/registry.rs`, который параллельно опрашивает до `MAX_REGISTRY_DORKS` бесплатных источников реестра по всем сидам.
- Коррелятор усилен: канонизация телефонов (`8...` → `7...`), email, ников, доменов, URL и имен; связывание email-локаль ↔ логин; нечёткое сравнение имён (Levenshtein + Jaccard); транзитивное объединение через union-find; confidence учитывает число независимых источников и категорий.
- Добавлена локальная dHash-сверка эталона с аватарами (`src/face.rs`) — включается `FACE_MATCH_ENABLED`.
- Найден и исправлен баг канонизации российских номеров (`+7...` и `8...` не сливались).
- Тесты: 11 тестов, покрывают нормализацию, канонизацию, нечёткие имена, связывание вариантов, dHash, реестр и пропуски источников. Проверки `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` проходят.

## 4. Продакшен-готовность (выполнено)

- Валидация конфигурации при старте (`Config::validate`): границы лимитов, существование реестра, TOR-прокси; режим `cargo run -- --check`.
- `.env` загружается через `dotenvy` до чтения конфигурации (иначе `BOT_TOKEN` из файла не виделся).
- Логирование `tracing` с `LOG_LEVEL`; все ошибки API проходят через `redact`, токен никогда не попадает в логи.
- Graceful shutdown по SIGINT/SIGTERM; таймаут getUpdates уменьшен до 10 с.
- Добавлены `Dockerfile` (multi-stage), `.dockerignore`, `docker-compose.yml`, CI `.github/workflows/ci.yml`.
- Создан и проверен `.gitignore`: `.env`, `target/`, `*.log` игнорируются; `.env.example`, `Cargo.lock`, `src/sources.yaml` остаются отслеживаемыми. Проверено через `git check-ignore` во временном репозитории.
- Сканирование исходников на захардкоженные токены: ничего не найдено. Реестр содержит 357 источников (платные удалены).
- Итог проверок: `cargo fmt --check`, `cargo clippy -- -D warnings`, 13/13 тестов, `cargo run -- --check`.

## 5. CI и системные зависимости (выполнено)

- В CI добавлены job'ы `check-fontconfig`, `lint`, `test`, `build`, `docker`; в каждый job, где компилируется Rust, установлены `libfontconfig1-dev` и `pkg-config` — это устраняет падение `yeslogic-fontconfig-sys v6.0.2` (`Package 'fontconfig' not found`).
- Добавлен `tests/system_deps.rs`: тест `fontconfig_is_available_for_plotters` проверяет `pkg-config --exists fontconfig` и даёт понятное сообщение с командой установки; тест `graph_renders_with_system_fonts` проверяет, что рендер PNG с системными шрифтами не падает.
- `cargo clippy --all-targets --locked -- -D warnings` выявил и исправлен лишний clone в `tests/basic.rs`.
- Проверки: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked --all-targets` (13 + 2 теста), валидация YAML CI.

## 6. Удаление платных источников (выполнено)

- Из `src/sources.yaml` удалены все 45 записей с `access: paid`; реестр сократился до 357 источников.
- Из каталога в `PLAN.md` удалены все позиции с пометкой `[К]`, обновлены легенда и ограничения.
- Тест `marks_unavailable_sources` теперь проверяет отсутствие платных источников и корректную обработку login/Tor.
- Проверено: 0 записей `paid` в реестре и каталоге, 15/15 тестов, clippy/fmt чисто.

## 7. Максимальный сбор по TG-нику и чистый отчёт (выполнено)

- Найдена первопричина пустых отчётов: сид `tg` не совпадал с источниками, у которых `inputs` содержат `username`; добавлен алиас в `sources::matches`.
- Отчёт в чат теперь содержит только найденное: все находки (включая несвязанные) и связанные профили; раздел «не проверено» и предупреждения остаются только в JSON.
- `telegram.rs`: публичное превью `t.me/s`, аватар, первая/последняя публикация, TGStat/Telemetr, поиск упоминаний даты регистрации и телефона.
- `username.rs`: ~120 сайтов, параллельные проверки, подтверждение профиля по содержимому страницы (отсекает ложные 200-е).
- `registry.rs`: для TG-сидов три шаблона запроса на источник, лимит 800 задач; реестр учитывает `tg`.
- Добавлен CLI-режим `--scan <сиды>` для локальной проверки без Telegram.
- Живой прогон `@durov`: 224 находки, аватар и даты публикаций; `cargo test` 16/16, clippy/fmt чисто.

## 8. Контейнерный деплой и автообновление (выполнено)

- Локальный процесс `nohup` заменён контейнером `godeye` (`docker compose`, `container_name: godeye`, `restart: unless-stopped`).
- Добавлен `scripts/update_container.sh` и цель `make update`: после любого изменения бота пересобирает образ, пересоздаёт контейнер и выводит логи.
- В `docker-compose.yml` добавлен `develop.watch` для `docker compose up --watch` — автоматическая пересборка при изменении `src/`, `Cargo.toml`, `Cargo.lock`, `Dockerfile`.
- Контейнер запущен и работает: 357 источников, лог без токена.

## 9. Кликабельные ссылки и уровни поиска (выполнено)

- В Telegram-отчёте (`report::telegram_html`) каждая находка выводится как кликабельный текст `<a href="...">платформа: описание</a>`; голые URL больше не печатаются. HTML экранируется, `sendMessage` отправляется с `parse_mode=HTML`.
- Добавлен уровень поиска `1|2|3`: `/level N` в чате, `SEARCH_LEVEL` в `.env`, `--level N` в CLI. Пороги уверенности: `1` — 0.75, `2` — 0.35, `3` — 0.05; уровень также ограничивает приоритет источников и число поисковых шаблонов.
- `Report` хранит уровень; JSON и Markdown показывают его в заголовке.
- Локальные проверки прогонялись для разных уровней; `cargo test` 18/18, clippy/fmt чисто; контейнер обновлён через `make update`.

## 10. Проверка ссылок (выполнено)

- Добавлен `src/verifier.rs`: каждая находка с URL проверяется параллельно — HTTP-статус, `Content-Type` (для изображений достаточно статуса), заголовок и начало тела на признаки `404 / Not Found / страница не найдена / пользователь не найден`.
- Нерабочие ссылки и мягкие 404 отбрасываются до корреляции и попадания в отчёт; счётчик отброшенных пишется в `warnings` (только JSON).
- Тесты `detects_not_found_pages` покрывают жёсткий 404, русский «страница не найдена» и обычную страницу, где слова «404/not found» встречаются в тексте.
- Живой прогон `@durov` (уровень 2): 216 проверенных находок, видимых страниц «не найдено» в отчёте нет; `cargo test` 19/19, clippy/fmt чисто; контейнер обновлён.
