# Библиотека причёсок Voxy

Пресеты для конструктора причёсок (`tools/hair-constructor`), нативного предпросмотра
(`cargo run -p voxy_app --example hair_constructor`) и фотогалереи
(`crates/voxy_app/examples/hair_gallery.rs`). Каждый файл — полный плоский набор
параметров из `assets/characters/hair-controls.json` (38 регуляторов в 7 группах):
ключи перечислены явно, значения входят в диапазоны схемы. Пустой объект `{}`
соответствует каноническому гроуму (короткая слоистая стрижка).

30 пресетов покрывают 18 архетипов (`style`; в схеме доступны 23): прямые и волнистые,
каре и лоб, пикси, кудри и афро, чёлку набок и длинную чёлку-шторку, хвосты, пучки,
полусобранные, косу, косу-рыбку, косу-венец и два пучка. Одиннадцать пресетов новые:
шесть геометрических (`fishtail-braid`, `space-buns`, `curly-fringe`, `wavy-bob`,
`afro-puff`, `long-curtain-bangs`) и пять цветовых (`brown-to-blonde-ombre`,
`sun-kissed-balayage`, `auburn-highlights`, `platinum-roots`, `salt-and-pepper`).
Четыре пресета-пигмента (`platinum-blonde`, `copper-red`, `jet-black`, `silver-gray`)
используют каноническую геометрию `short-layered` и различаются цветом/тоном.

## Пресеты

| Файл | Название | Архетип | Длина, м | Назначение | Ключевые параметры |
|---|---|---|---:|---|---|
| `afro-puff.json` | Афро-пуф | `afro` | 0.16 | Собранные в высокий округлый пуф мелкие кудри с чётким объёмом у макушки. | style=afro, length=0.16 м; density=1.2; volume_lift=0.65; layering=0.1; frizz=0.6; flyaways=0.45; clump=0.3; clump_size=0.65; pigment eum=0.9 pheo=0.12 gray=0; roughness=0.5; cuticle=0.35; color_variation=0.2 |
| `auburn-highlights.json` | Рыжеватые блики | `beach-waves` | 0.54 | Тёплые медно-рыжие блики на волнах средней длины с живым блеском. | style=beach-waves, length=0.54 м; volume_lift=0.18; layering=0.4; parting=center; wave=0.006 м @ 3 cycles/m; frizz=0.25; flyaways=0.3; clump=0.35; clump_size=0.45; pigment eum=0.52 pheo=0.58 gray=0; roughness=0.36; tip_eumelanin_delta=-0.18; tip_pheomelanin_delta=0.25; highlight_strength=0.5; highlight_frequency=3; lowlight_strength=0.25; color_variation=0.4 |
| `beach-waves.json` | Пляжные волны | `beach-waves` | 0.56 | Текстурные волны с лёгкой растрёпанностью, прядями у лица и матовой поверхностью. | style=beach-waves, length=0.56 м; volume_lift=0.18; layering=0.4; parting=center; wave=0.006 м @ 3 cycles/m; frizz=0.3; flyaways=0.35; clump=0.35; clump_size=0.45; pigment eum=0.42 pheo=0.55 gray=0; roughness=0.36 |
| `bob.json` | Каре | `bob` | 0.21 | Короткое каре до подбородка с мягким объёмом и аккуратной линией среза. | style=bob, length=0.21 м; density=1.05; volume_lift=0.1; layering=0.1; parting=right; fringe_length=0.075 м, sweep=0.15; clump=0.55; clump_size=0.35; pigment eum=0.78 pheo=0.22 gray=0; roughness=0.3; cuticle=0.55 |
| `braid.json` | Коса | `braid` | 0.55 | Собранная коса через плечо с гладкими прядями у лица и мягким объёмом у корней. | style=braid, length=0.55 м; density=0.9; volume_lift=0.05; layering=0.1; parting=center; clump=0.55; clump_size=0.35; tie_height=0.3; tie_tightness=0.75; tie_hold=0.95; pigment eum=0.68 pheo=0.32 gray=0; roughness=0.34; cuticle=0.55 |
| `braided-crown.json` | Коса-венец | `braided-crown` | 0.42 | Плетение вокруг головы с собранными концами и мягким объёмом у пробора. | style=braided-crown, length=0.42 м; density=0.72; volume_lift=0.06; layering=0.1; clump=0.5; clump_size=0.4; tie_tightness=0.75; tie_hold=0.92; pigment eum=0.7 pheo=0.3 gray=0; roughness=0.34; cuticle=0.55 |
| `brown-to-blonde-ombre.json` | Омбре из тёмного в блонд | `sleek-long` | 0.56 | Плавный переход от тёмных корней к светлым концам на гладких длинных волосах. | style=sleek-long, length=0.56 м; density=0.95; volume_lift=0.06; layering=0.15; parting=center; clump=0.7; clump_size=0.3; pigment eum=0.78 pheo=0.24 gray=0; roughness=0.22; cuticle=0.65; tip_eumelanin_delta=-0.58; tip_pheomelanin_delta=0.22; highlight_strength=0.35; lowlight_strength=0.15; color_variation=0.35 |
| `coily-afro.json` | Мелкие кудри | `afro` | 0.2 | Плотные мелкие кудри с высоким объёмом вокруг головы и мягким контуром. | style=afro, length=0.2 м; density=1.35; volume_lift=0.55; layering=0.15; frizz=0.65; flyaways=0.55; clump=0.25; clump_size=0.7; pigment eum=0.9 pheo=0.12 gray=0; roughness=0.5; cuticle=0.35 |
| `copper-red.json` | Медно-рыжие | `short-layered` | 0.3 | Насыщенный медный пигмент с тёплым отблеском на канонической короткой слоистой стрижке. | style=short-layered, length=0.3 м; fringe_length=0.05 м, sweep=0; pigment eum=0.28 pheo=0.85 gray=0; roughness=0.3; cuticle=0.6 |
| `curly-fringe.json` | Кудри с чёлкой | `curly` | 0.34 | Упругие кудри средней длины с короткой вьющейся чёлкой у лица. | style=curly, length=0.34 м; volume_lift=0.25; layering=0.2; fringe_length=0.085 м, sweep=0.25; curl_tightness=0.08, radius=0.011 м; frizz=0.35; flyaways=0.3; clump=0.6; clump_size=0.3; pigment eum=0.58 pheo=0.48 gray=0; color_variation=0.2 |
| `curly.json` | Кудри | `curly` | 0.34 | Упругие спиральные кудри средней длины с выраженной текстурой завитка. | style=curly, length=0.34 м; density=1.1; volume_lift=0.25; layering=0.2; curl_tightness=0.08, radius=0.011 м; frizz=0.35; flyaways=0.3; clump=0.6; clump_size=0.3; pigment eum=0.58 pheo=0.48 gray=0; roughness=0.42; cuticle=0.45 |
| `fishtail-braid.json` | Коса-рыбка | `fishtail-braid` | 0.55 | Собранная коса-рыбка через плечо с плетёным рельефом и гладкими прядями у лица. | style=fishtail-braid, length=0.55 м; density=0.9; volume_lift=0.05; layering=0.1; parting=center; clump=0.55; clump_size=0.35; tie_height=0.3; tie_tightness=0.75; tie_hold=0.95; pigment eum=0.72 pheo=0.28 gray=0; highlight_strength=0.2; lowlight_strength=0.15; color_variation=0.3 |
| `half-up.json` | Полусобранные | `half-up` | 0.55 | Верхние пряди собраны сзади, нижние распущены мягкой волной. | style=half-up, length=0.55 м; volume_lift=0.12; parting=center; wave=0.003 м @ 8 cycles/m; flyaways=0.12; clump=0.55; clump_size=0.35; tie_height=0.8; tie_tightness=0.8; pigment eum=0.7 pheo=0.28 gray=0; roughness=0.32; cuticle=0.58 |
| `high-ponytail.json` | Высокий хвост | `high-ponytail` | 0.55 | Собранные в высокий хвост волосы с гладкими прядями у лица и упругой фиксацией. | style=high-ponytail, length=0.55 м; density=0.95; volume_lift=0.05; layering=0.15; wave=0.002 м @ 6 cycles/m; clump=0.6; clump_size=0.35; tie_height=0.9; tie_tightness=0.85; tie_hold=0.95; roughness=0.28; cuticle=0.6 |
| `jet-black.json` | Иссиня-чёрные | `short-layered` | 0.3 | Глубокий тёмный пигмент с холодным глянцевым бликом на канонической стрижке. | style=short-layered, length=0.3 м; fringe_length=0.05 м, sweep=0; pigment eum=0.97 pheo=0.05 gray=0; roughness=0.24; cuticle=0.68 |
| `lob.json` | Лоб | `lob` | 0.33 | Удлинённое каре до плеч с лёгкой волной и естественной слоистостью. | style=lob, length=0.33 м; volume_lift=0.1; layering=0.25; parting=center; wave=0.003 м @ 2 cycles/m; clump=0.5; clump_size=0.4; pigment eum=0.65 pheo=0.32 gray=0; roughness=0.32; cuticle=0.55 |
| `long-curtain-bangs.json` | Длинная чёлка-шторка | `side-swept-bangs` | 0.58 | Удлинённая чёлка-шторка набок и гладкая длина до плеч с мягким объёмом. | style=side-swept-bangs, length=0.58 м; volume_lift=0.12; layering=0.35; parting=center; fringe_length=0.18 м, sweep=0; wave=0.004 м @ 8 cycles/m; flyaways=0.12; clump=0.55; clump_size=0.4; pigment eum=0.74 pheo=0.24 gray=0; highlight_strength=0.15; color_variation=0.25 |
| `low-bun.json` | Низкий пучок | `low-bun` | 0.42 | Аккуратный пучок на затылке с гладкой укладкой и мягкими прядями у лица. | style=low-bun, length=0.42 м; density=0.9; volume_lift=0.05; layering=0.12; parting=center; clump=0.5; clump_size=0.4; tie_height=0.15; tie_tightness=0.8; tie_hold=0.95; pigment eum=0.76 pheo=0.24 gray=0; roughness=0.3; cuticle=0.6 |
| `pixie.json` | Пикси | `pixie` | 0.11 | Короткая стрижка с рваной чёлкой, объёмом у макушки и открытыми висками. | style=pixie, length=0.11 м; density=0.95; volume_lift=0.35; layering=0.55; parting=left; fringe_length=0.055 м, sweep=0.35; frizz=0.15; flyaways=0.2; clump=0.35; clump_size=0.45; pigment eum=0.55 pheo=0.42 gray=0; roughness=0.38 |
| `platinum-blonde.json` | Платиновая блондинка | `short-layered` | 0.3 | Холодный светлый пигмент на канонической короткой слоистой стрижке с выраженным блеском. | style=short-layered, length=0.3 м; fringe_length=0.05 м, sweep=0; pigment eum=0.1 pheo=0.18 gray=0; roughness=0.24; cuticle=0.7 |
| `platinum-roots.json` | Платиновые корни | `sleek-long` | 0.5 | Холодные платиновые корни с тёплым затемнением к кончикам на длинных гладких волосах. | style=sleek-long, length=0.5 м; density=0.92; volume_lift=0.05; layering=0.12; parting=center; clump=0.75; clump_size=0.28; pigment eum=0.14 pheo=0.16 gray=0; roughness=0.24; cuticle=0.65; tip_eumelanin_delta=0.6; tip_pheomelanin_delta=-0.02; highlight_strength=0.2; lowlight_strength=0.1; color_variation=0.25 |
| `salt-and-pepper.json` | Соль с перцем | `soft-waves` | 0.42 | Соль с перцем: тёмная база с выраженной сединой и живыми бликами на мягких волнах. | style=soft-waves, length=0.42 м; density=0.95; volume_lift=0.12; parting=left; wave=0.004 м @ 2 cycles/m; frizz=0.15; flyaways=0.18; clump=0.45; clump_size=0.4; pigment eum=0.78 pheo=0.2 gray=0.25; roughness=0.36; tip_gray_delta=0.35; highlight_strength=0.25; lowlight_strength=0.3; color_variation=0.75 |
| `side-swept-bangs.json` | Косые пряди | `side-swept-bangs` | 0.42 | Удлинённая чёлка набок, гладкая длина до плеч и лёгкий боковой объём. | style=side-swept-bangs, length=0.42 м; volume_lift=0.1; layering=0.35; parting=left; fringe_length=0.125 м, sweep=0.95; wave=0.002 м @ 6 cycles/m; clump=0.55; clump_size=0.4; pigment eum=0.72 pheo=0.25 gray=0; roughness=0.33; cuticle=0.55 |
| `silver-gray.json` | Серебристая седина | `short-layered` | 0.3 | Светлая седина с естественным переходом тона на канонической короткой слоистой стрижке. | style=short-layered, length=0.3 м; fringe_length=0.05 м, sweep=0; pigment eum=0.5 pheo=0.15 gray=0.85; roughness=0.36; cuticle=0.45 |
| `sleek-long.json` | Гладкие длинные | `sleek-long` | 0.62 | Прямые блестящие волосы до лопаток с боковым пробором и лёгким объёмом у корней. | style=sleek-long, length=0.62 м; density=0.92; volume_lift=0.05; layering=0.1; parting=center; clump=0.85; clump_size=0.25; pigment eum=0.82 pheo=0.18 gray=0; roughness=0.22; cuticle=0.65 |
| `soft-waves.json` | Мягкие волны | `soft-waves` | 0.5 | Крупная мягкая волна средней длины с естественным объёмом и живым контуром. | style=soft-waves, length=0.5 м; volume_lift=0.1; parting=left; wave=0.004 м @ 2 cycles/m; frizz=0.12; flyaways=0.12; clump=0.55; clump_size=0.4; pigment eum=0.64 pheo=0.38 gray=0; roughness=0.32; cuticle=0.55 |
| `space-buns.json` | Два пучка | `space-buns` | 0.42 | Два симметричных пучка по бокам макушки с мягкими прядями у лица. | style=space-buns, length=0.42 м; density=0.9; volume_lift=0.1; layering=0.2; parting=center; clump=0.55; clump_size=0.4; tie_tightness=0.8; tie_hold=0.95; pigment eum=0.6 pheo=0.36 gray=0; color_variation=0.25 |
| `sun-kissed-balayage.json` | Балаяж sun-kissed | `soft-waves` | 0.52 | Тёплые выгоревшие пряди на мягких волнах средней длины с эффектом солнечных бликов. | style=soft-waves, length=0.52 м; volume_lift=0.12; layering=0.32; parting=left; wave=0.004 м @ 2 cycles/m; frizz=0.15; flyaways=0.18; clump=0.45; clump_size=0.45; pigment eum=0.62 pheo=0.34 gray=0; roughness=0.32; cuticle=0.55; tip_eumelanin_delta=-0.42; tip_pheomelanin_delta=0.15; highlight_strength=0.55; highlight_frequency=2.5; lowlight_strength=0.2; color_variation=0.45 |
| `twin-tails.json` | Два хвоста | `twin-tails` | 0.45 | Два симметричных хвоста по бокам с объёмом у крепления и живыми концами. | style=twin-tails, length=0.45 м; density=0.9; volume_lift=0.08; layering=0.2; parting=center; wave=0.002 м @ 5 cycles/m; flyaways=0.12; clump=0.55; clump_size=0.35; tie_tightness=0.8; pigment eum=0.62 pheo=0.35 gray=0; roughness=0.32; cuticle=0.55 |
| `wavy-bob.json` | Волнистое каре | `bob` | 0.21 | Каре до подбородка с лёгкой волной, живым объёмом и мягкой линией среза. | style=bob, length=0.21 м; volume_lift=0.14; layering=0.12; parting=right; fringe_length=0.075 м, sweep=0.15; wave=0.007 м @ 15 cycles/m; frizz=0.12; flyaways=0.14; clump=0.55; clump_size=0.35; pigment eum=0.66 pheo=0.3 gray=0; color_variation=0.2 |

Русские названия и описания для интерфейса конструктора хранятся в
`tools/hair-constructor/preset-labels.json`; таблица выше и этот файл проверяются тестом
`tools/test_hair_presets.py`.

## Как пользоваться

Загрузить пресет в конструкторе можно из боковой панели «Библиотека пресетов», а также
кнопкой «Импорт JSON». Кнопка «Сохранить в библиотеку» атомарно записывает текущие
значения в новый файл `assets/characters/hair-presets/<id>.json`.

```sh
python3 tools/hair-constructor/server.py --preset /tmp/voxy-hair-current.json
cargo run -p voxy_app --example hair_constructor -- /tmp/voxy-hair-current.json
```

Для просмотра всей библиотеки в фотогалерее (rest + dynamics, авто-кадрирование):

```sh
python3 tools/render_hair_gallery.py --verify-determinism
```

## Семантика

- `style` задаёт архетип и базовые кривые; `length_m`, `volume_lift`, `layering`,
  `wave_*` и `curl_tightness` — дополнительные регулировки поверх базы стиля.
  `length_m` — запрошенная длина направляющей, которая ограничивается максимумом стиля.
- `frizz`, `flyaways`, `clump_*` и `strand_thickness_mm` — абсолютные параметры прядей и
  физического радиуса волокна (включая каноническую геометрию); `eumelanin`,
  `pheomelanin`, `gray` задают базовый пигмент (линейный цвет волокна и вариацию по
  волокнам).
- `roughness` и `cuticle` **живые в полном BSDF**: композитор `hair_material_shader`
  подставляет их в константы BSDF (ширины продольного/азимутального лобов, наклон
  кутикулы, усиление R/TRT/glint, длину поглощения, энергетическую компенсацию) — это
  пути галереи, `hair_render --hair-preset` и resident/secondary `female_render`.
  В prelit-превью конструктора (`hair_constructor`) и `female_render` по умолчанию/film
  полный BSDF не считается: `roughness`/`cuticle` там не видны. `ao_strength` управляет
  затенением корней/внутренних и нижних слоёв: в полном BSDF через `color.a` (CPU-путь),
  в prelit — как непрозрачное затемнение RGB (`mix(0.35, 1, ao)`, `alpha = 1`);
  GPU-резидентный scatter пока пишет `alpha = 1.0`, т.е. AO там отсутствует.
- Группа «Свет и цвет»: `tip_eumelanin_delta`, `tip_pheomelanin_delta`, `tip_gray_delta`
  задают сдвиг пигмента к кончикам; `highlight_strength`/`highlight_frequency` — светлые
  пряди-блики, `lowlight_strength` — тёмные пряди, `color_variation` — разброс цвета
  между волокнами. Всё это влияет на `color.rgb` волокна и видно во всех CPU-путях
  (включая prelit-превью конструктора), а в полном BSDF — вместе с AO/roughness/cuticle.
- `tie_style = auto` выбирает завязку по стилю; `tie_height`, `tie_tightness`,
  `tie_hold` управляют собранными укладками. `tie_hold` задаёт авторскую фиксацию
  укладки (жёсткость/удержание), а не физический лак. Собранные стили получают видимые
  обмотки/ленты у крепления, `braided-crown` — объёмный плетёный гребень, `fishtail-braid`
  — плетение «рыбка», `space-buns` — два боковых пучка.
- Значения по умолчанию (и пустой пресет `{}`) сохраняют канонический гроум
  бит-в-бит; генерация детерминирована и не использует случайных зёрен вне
  фиксированных формул.
- Пресеты — художественные ориентиры, а не измеренные стрижки. Крайние сочетания
  параметров могут требовать ручной проверки; пригодность гроума к контакту и
  симуляции проверяется Rust-тестами генератора (часть — за `--features slow-tests`),
  а визуальное различие стилей и устойчивость в динамике — галереей.

## Ограничения

- `color.a`/AO живёт в CPU-потоке гроума (канонический и пресеты) в полном BSDF;
  prelit-пути (`hair_constructor`, `female_render` по умолчанию/film) применяют AO как
  непрозрачное затемнение RGB; GPU-резидентный scatter-путь пока пишет `alpha = 1.0`,
  поэтому в нём AO не применяется. Полный BSDF с `roughness`/`cuticle` доступен в
  галерее, `hair_render --hair-preset` и `female_render --secondary-motion` (без `--film`)
  / `--gpu-hair-render`.
- `braided-crown` и собранные укладки — стилизованные приближения, не физическая
  симуляция плетения; `high-ponytail` — хвост из точки на макушке.
- Сдвиги пигмента к кончикам линейны по длине направляющей; резкие цветовые переходы
  (например, «платиновые корни») выглядят как градиент, а не как окрашивание отдельных
  волос.

## Проверка

```sh
python3 -m unittest tools.test_hair_presets
python3 -m unittest tools.test_hair_constructor
```
