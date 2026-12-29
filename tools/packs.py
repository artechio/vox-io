"""Draws the icon packs an admin can choose from for channels, groups and the server: `packs/*.json`, one file each.

    python3 tools/packs.py <folder>     fetches the sources into the folder (about 60 MB, once) and writes the packs
    python3 tools/packs.py <folder> look.png     also one picture of everything, to look at

Run it by hand, never in Actions. Needs Playwright. The app has none of this inside: it asks for a pack in the `main` branch when an admin
opens it (`core/src/packs.rs`), so a new icon reaches everybody without an update. The order may change; nothing remembers a place in it.
One set, one look: every icon is a single colour, so the app can draw it in the colour of its theme (`tinted` in `ui/looks.js`); other clients
see it white on a dark tile. A sheet holds only the shapes, white on nothing, 32 x 32 each, which is what a server takes, in `COLS` columns.
Where they come from stands in `packs/README.md`.

A line is: name | other words to find it by, `_` inside one of several words | source. Sources: `a:` Arcticons, `b:` theSVG, `t:` Tabler,
`l:` Lucide, `p:` Papirus, whose pictures are coloured: what stands out from their background becomes the shape (look at the picture
afterwards); `x:` letters in a frame, for a game whose logo is in none of the sets."""
import asyncio, base64, io, json, re, subprocess, sys, tarfile, urllib.request
from pathlib import Path

ROOT, COLS, CELL = Path(__file__).resolve().parent.parent, 24, 32
PAPIRUS = 'https://codeload.github.com/PapirusDevelopmentTeam/papirus-icon-theme/tar.gz/refs/heads/master'
NPM = {'a': 'arcticons', 'b': 'thesvg', 't': 'tabler', 'l': 'lucide'}

GAMES = '''
Counter-Strike 2|cs2 csgo cs_go کانتر سی‌اس counter_strike cs cs_1.6 css سی_اس سی_اس_گو counterstrike|b:counter-strike
Dota 2|dota دوتا|b:dota-2
Valorant|val ولورانت والورانت|b:valorant
League of Legends|lol لول لیگ_آو_لجندز|b:league-of-legends
Fortnite|فورتنایت|a:fortnite
PUBG|battlegrounds پابجی|a:pubg
PUBG Mobile|پابجی_موبایل|a:pubg-mobile
Apex Legends|ایپکس اپکس apex|a:apex-legends
Overwatch|ow اورواچ|p:overwatch
Rainbow Six Siege|r6 rainbow رینبو_سیج rainbow_six siege|a:rainbow-six-mobile
Call of Duty|cod کالاف کال_آف_دیوتی black_ops modern_warfare mw3 بلک_اپس|a:call-of-duty
Call of Duty: Warzone|cod warzone وارزون کالاف warzone|a:cod-warzone
Rocket League|rl راکت_لیگ|a:rocket-league-sideswipe
Minecraft|mc ماینکرفت|a:minecraft
Grand Theft Auto V|gta_5 gta_v جی_تی_ای gta gta5 gtav|a:gtav-manual
FiveM|gta_rp فایوام فایو_ام five_m|b:fivem
GTA: San Andreas|gta_sa سن_آندریاس جی_تی_ای san_andreas|a:gta-sa
GTA: Vice City|gta_vc وایس_سیتی جی_تی_ای vice_city|a:gta-vc
GTA III|gta_3 جی_تی_ای|a:gta-iii
Red Dead Redemption|rdr رد_دد red_dead rdr2|a:red-dead-redemption
World of Warcraft|wow warcraft وارکرفت|x:WoW
Battlefield|bf battlefield_6 bf6 بتلفیلد|x:BF
Escape from Tarkov|tarkov eft تارکوف|x:EFT
Rust|بازی_راست|a:rust
ARK: Survival|ark آرک ark|a:ark-survival
Among Us|امانگ_آس|a:amongus
Fall Guys|فال_گایز|a:fall-guys
Stumble Guys|استامبل_گایز|a:stumble-guys
Roblox|روبلاکس|a:roblox
Genshin Impact|گنشین genshin|a:genshin-impact
Honkai: Star Rail|hsr هونکای honkai star_rail|a:honkai-star-rail
Zenless Zone Zero|zzz زنلس|a:zenless-zone-zero
Wuthering Waves|wuwa ووترینگ|a:wuthering-waves
Hearthstone|هارت_استون|a:hearthstone
Diablo|دیابلو diablo_4 d4|a:diablo-immortal
Destiny 2|دستینی destiny|a:destiny-2
World of Tanks|wot wot|a:tank
War Thunder|wt وار_تاندر|a:tank-alt
Warframe|وارفریم|a:warframe
Cyberpunk 2077|سایبرپانک cyberpunk|x:CP77
The Witcher 3|ویچر witcher witcher_3|p:the-witcher-3
Skyrim|elder_scrolls اسکایریم|a:skyrim
Hollow Knight|هالو_نایت|a:hollow-knight
Silksong|hollow_knight هالو_نایت|a:hollow-knight-silksong
Terraria|تراریا|a:terraria
Stardew Valley|استاردو stardew|a:stardew-valley
Valheim|والهایم|p:valheim
Phasmophobia|فاسموفوبیا فازمو phasmo|p:phasmophobia
Project Zomboid|zomboid زامبوید zomboid|p:project-zomboid
Left 4 Dead 2|l4d2 لفت_فور_دد left_4_dead_2|x:L4D2
Team Fortress 2|tf2 تیم_فورترس team_fortress|p:team-fortress2
Garry's Mod|gmod گریز_ماد|p:garrysmod
Half-Life|هاف_لایف|a:half-life
Portal|پورتال|p:portal
Payday 2|پی_دی|p:payday2
Killing Floor|کیلینگ_فلور|p:killing-floor
Insurgency|اینسرجنسی|p:insurgency
Unturned|آنترند|x:UNT
Don't Starve Together|dst دونت_استارو dont_starve|a:dont-starve
Dying Light|داینگ_لایت|p:dying-light
Dead Island|دد_آیلند|p:dead-island
Borderlands 2|بوردرلندز borderlands|p:borderlands-2
BioShock Infinite|بایوشاک|x:BIO
Doom|doom_eternal|a:doom
Quake III|کوییک quake|p:quake3
Metro 2033|مترو_2033|x:MTR
Tomb Raider|تام_ریدر لارا|p:tomb-raider
Tekken 7|تیکن tekken|p:tekken-7
Mortal Kombat|mk مورتال_کمبت|a:mortal-kombat
Skullgirls||a:skullgirls
Brawlhalla|براولهالا|a:brawlhalla
Forza Horizon 5|فورزا forza|a:forza
Asphalt|آسفالت|a:asphalt-9
F1|فرمول_یک|b:f1
DiRT Rally|رالی|x:DiRT
BeamNG.drive|بیم|p:beamng-drive
Euro Truck Simulator 2|ets2 یورو_تراک euro_truck ets|x:ETS2
Cities: Skylines|سیتیز|x:CITY
The Sims 4|سیمز sims|a:sims-freeplay
EA Sports FC|fifa فیفا ea_fc fc fc25 fc26|a:ea-sports-fc-companion
eFootball|pes پی_ای_اس پس_فوتبال|a:efootball
NBA 2K||a:nba-2k-mobile
Age of Empires II|aoe عصر_امپراتوری age_of_empires|x:AoE
Civilization VI|civ سیویلیزیشن تمدن civilization|x:CIV
Company of Heroes 2|coh|x:CoH
Total War|توتال_وار|x:TW
Crusader Kings|ck2|x:CK
Europa Universalis IV|eu4|x:EU4
Stellaris|استلاریس|x:STL
XCOM 2|ایکس_کام|x:XCOM
RimWorld|ریم_ورلد|x:RIM
Factorio|فکتوریو|p:factorio
Satisfactory|ستیسفکتوری|p:satisfactory
Space Engineers||x:SE
No Man's Sky|nms no_mans_sky|a:no-mans-sky
Kerbal Space Program|ksp|x:KSP
Barotrauma||x:BARO
Oxygen Not Included|oni|x:ONI
Black Desert|bdo بلک_دزرت|p:black-desert
Albion Online|آلبیون|a:albion-online
RuneScape|osrs رون_اسکیپ|a:runescape
EVE|ایو|a:eve-echoes
Dead Cells|دد_سلز|a:dead-cells
Cuphead|کاپ_هد|a:cuphead
Slay the Spire||a:slay-the-spire
Enter the Gungeon||a:enter-the-gungeon
The Binding of Isaac|isaac آیزاک|x:ISAAC
Undertale|آندرتیل|a:undertale
Deltarune|دلتارون|x:DR
Celeste||a:celeste
Limbo|لیمبو|a:limbo
Overcooked|اورکوکد|p:overcooked
Worms||x:WRM
Tabletop Simulator|tts رومیزی|x:TTS
Totally Accurate Battle Simulator|tabs|x:TABS
Beat Saber|vr بیت_سیبر|x:BS
osu!|اسو|a:osu
Muse Dash||a:muse-dash
A Dance of Fire and Ice|adofai|a:a-dance-of-fire-and-ice
Geometry Dash|gd جئومتری_دش|a:geometry-dash
Clash of Clans|coc کلش clash|a:clash-of-clans
Clash Royale|کلش_رویال|a:clash-royale
Brawl Stars|براول_استارز brawl|a:brawlstars
Squad Busters|اسکواد_باسترز|a:squad-busters
Mobile Legends|mlbb موبایل_لجندز|a:mobile-legends-bang-bang
Wild Rift|lol لول_موبایل|a:wild-rift
Arena of Valor|aov|a:arena-of-valor
Free Fire|فری_فایر|a:free-fire
Standoff 2|استندآف standoff|a:standoff
Critical Ops|کریتیکال_آپس|a:critical-ops
Delta Force|دلتا_فورس|a:delta-force
Farlight 84|فارلایت|a:farlight-84
Shadow Fight|شادو_فایت|a:shadow-fight-3
Pokémon GO|pokemon پوکمون pokemon_go|a:pokemon-go
Arknights|آرکنایتس|a:arknights
Blue Archive|بلو_آرکایو|a:blue-archive
Azur Lane||a:azur-lane
Soul Knight|سول_نایت|a:soul-knight
Yu-Gi-Oh!|یوگی|a:yu-gi-oh
Gwent|گوئنت|a:gwent
Angry Birds|انگری_بردز|a:angry-birds
Plants vs. Zombies|pvz زامبی|a:plants-vs-zombies
Subway Surfers|ساب‌وی|a:subwaysurf
Uno|اونو|a:uno
8 Ball Pool|بیلیارد|a:8-ball-pool
Plato|پلاتو|a:plato
Lichess||a:lichess
Alan Wake|آلن_ویک|p:alan-wake
Outlast|اوت_لست|x:OUT
Life Is Strange|لایف_ایز_استرنج|p:life-is-strange
Baba Is You||a:baba-is-you
Assassin's Creed|ac اساسین|a:assassins-creed
Trackmania|ترک_مانیا|x:TM
X-Plane||p:x-plane
Battle for Wesnoth||a:battleforwesnoth
OpenTTD||a:openttd
Marvel Rivals|marvel مارول_رایولز|x:MR
Elden Ring|الدن_رینگ|x:ELDEN
Helldivers 2|helldivers هلدایورز|x:HD2
Sea of Thieves|sot سی_آو_تیوز|x:SoT
Dead by Daylight|dbd دد_بای_دیلایت|x:DBD
Path of Exile|poe path_of_exile_2|x:PoE
Baldur's Gate 3|bg3 baldurs_gate بالدورز|x:BG3
Monster Hunter|mhw مانستر_هانتر|x:MH
DayZ|دی_زد|x:DayZ
Arma|arma_3 arma_reforger آرما|x:ARMA
Squad||x:SQD
Hell Let Loose|hll|x:HLL
Lethal Company|لیتال_کمپانی|x:LC
R.E.P.O.|repo ریپو|x:REPO
PEAK||x:PEAK
Palworld|پالورلد|x:PAL
Lost Ark|لاست_آرک|x:LA
StarCraft|sc2 استارکرفت|x:SC
Star Citizen||x:STAR
Smite||x:SMITE
Need for Speed|nfs نید_فور_اسپید|x:NFS
Mafia|مافیا_2|x:MAFIA
'''
APPS = '''
Steam|استیم|t:brand-steam
Epic Games|اپیک|b:epic-games
Riot Games|رایوت|b:riot-games
Battle.net|blizzard بلیزارد battlenet|a:battlenet
Ubisoft|uplay یوبی_سافت|b:ubisoft
EA|ای_ای|b:ea
Rockstar Games|راک_استار|b:rockstar-games
PlayStation|ps5 ps4 پلی_استیشن ps پی_اس|b:playstation
Xbox|ایکس_باکس|t:brand-xbox
Nintendo Switch|نینتندو_سوییچ|t:device-nintendo
Discord|دیسکورد|t:brand-discord
Twitch|توییچ|t:brand-twitch
Kick|کیک_استریم|t:brand-kick
YouTube|یوتیوب|t:brand-youtube
Aparat|آپارات|b:aparat
OBS||b:obs-studio
Spotify|اسپاتیفای|t:brand-spotify
SoundCloud|ساندکلاد|t:brand-soundcloud
Apple Music|اپل_موزیک|b:apple-music
Netflix|نتفلیکس|t:brand-netflix
Crunchyroll|کرانچی_رول|b:crunchyroll
Telegram|تلگرام|t:brand-telegram
WhatsApp|واتساپ|t:brand-whatsapp
Instagram|اینستاگرام اینستا|t:brand-instagram
TikTok|تیک_تاک|t:brand-tiktok
X|twitter توییتر|t:brand-x
Reddit|ردیت|t:brand-reddit
Facebook|فیسبوک|t:brand-facebook
GitHub|گیت_هاب|t:brand-github
Patreon|پترئون|b:patreon
Chrome|کروم|t:brand-chrome
'''
SIGNS = '''
Music|موزیک آهنگ|t:music
Headphones|هدفون|t:headphones
Microphone|میکروفون|t:microphone-2
Studio|ضبط استودیو|t:microphone
Radio|رادیو|t:radio
Loud|speaker talk صدا گفتگو|t:volume
Muted|silent ساکت بی‌صدا|t:volume-off
Asleep|afk sleep خواب|t:zzz
Bed|afk خواب تخت|t:bed
Hourglass|wait waiting انتظار صبر|t:hourglass
Coffee|break lobby قهوه استراحت|t:coffee
Lobby|home house خونه لابی|t:home
Door|entrance ورودی درب|t:door
Wave|welcome hello سلام خوش_اومدی|t:hand-stop
People|friends squad دوستا اکیپ|t:users
Talk|chat گپ چت|t:message-circle
Controller|game بازی دسته|t:device-gamepad-2
Joystick|game بازی|t:device-gamepad
Die|dice تاس|t:dice-5
Chess|شطرنج|t:chess
Cards|joker ورق پاسور حکم|t:cards
Swords|pvp war جنگ|t:swords
Dagger|خنجر|t:sword
Bow|کمان|t:bow
Shield|guard clan سپر کلن|t:shield
Bomb|بمب|t:bomb
Target|aim هدف|t:target
Skull|جمجمه|t:skull
Ghost|horror روح ترسناک|t:ghost-2
Alien|فضایی|t:alien
Robot|bot ربات بات|t:robot
Wizard|mage جادوگر|t:wand
Detective|mafia کارآگاه مافیا|t:spy
Police|پلیس|t:badge
Dragon|اژدها|l:flame-kindling
Eagle|عقاب|l:bird
Shark||t:fish
Cat|گربه|t:cat
Dog|سگ|t:dog
Unicorn|تک‌شاخ|t:horse
Crown|owner admin تاج مالک مدیر|t:crown
Star|vip ستاره|t:star
Bright star|vip ستاره|t:stars
Diamond|vip الماس|t:diamond
Trophy|cup tournament جام مسابقه|t:trophy
First|rank رتبه یک طلا|t:medal
Muscle|زور قوی|t:barbell
Fire|hot آتیش آتش|t:flame
Lightning|fast برق سریع|t:bolt
Snowflake|یخ برف|t:snowflake
Explosion|انفجار|l:sparkles
Rocket|موشک|t:rocket
Airplane|travel هواپیما سفر|t:plane
Racing car|ماشین|t:car
Motorcycle|موتور|t:motorbike
Football|soccer فوتبال|t:ball-football
Basketball|بسکتبال|t:ball-basketball
Checkered flag|race مسابقه پایان|t:flag
Lock|private خصوصی قفل|t:lock
Open lock|public عمومی باز|t:lock-open
Key|کلید|t:key
Money|پول|t:coin
Gift|هدیه|t:gift
Party|مهمونی جشن|t:confetti
Cake|birthday تولد کیک|t:cake
Heart|قلب|t:heart
Flower|rose گل رز|t:rosette
Blossom|شکوفه|t:flower
Clover|luck شانس|t:clover
Sprout|newcomer تازه‌وارد|t:seedling
Pizza|پیتزا|t:pizza
Burger|همبرگر|t:burger
Popcorn|movie فیلم پاپ‌کورن|l:popcorn
Film|movie فیلم سینما|t:movie
Television|تلویزیون|t:device-tv
Camera|عکس دوربین|t:camera
Art|هنر نقاشی|t:palette
Theatre|roleplay rp نمایش رول_پلی|t:masks-theater
Guitar|گیتار|l:guitar
Piano|پیانو|t:piano
Drum|درام|l:drum
Books|study درس کتاب|t:books
School|study مدرسه دانشگاه درس|t:school
Work|office کار|t:briefcase
Laptop|computer کامپیوتر برنامه‌نویسی|t:device-laptop
Pencil|نوشتن|t:pencil
Note|rules قوانین یادداشت|t:notes
Pin|سنجاق مهم|t:pin
Bell|news خبر زنگ|t:bell
Megaphone|announcement اطلاعیه خبر|t:speakerphone
Information|help کمک راهنما|t:info-circle
Question|help سؤال کمک سوال|t:help-circle
Tools|support پشتیبانی ابزار|t:tools
Gear|settings تنظیمات|t:settings
Test|آزمایش|t:test-pipe
Idea|ایده|t:bulb
Search|جستجو|t:search
Warning|هشدار|t:alert-triangle
Forbidden|no_entry ممنوع|t:ban
Check|تیک|t:circle-check
Cross|ضربدر|t:circle-x
New|تازه جدید|t:new-section
Up|parent بالا|t:arrow-big-up
Castle|قلعه|t:building-castle
Tent|camp چادر کمپ|t:tent
Mountain|کوه|t:mountain
Volcano|آتشفشان|l:volcano
Map|نقشه|t:map
Globe|دنیا زمین|t:world
Sun|day خورشید روز|t:sun
Moon|night ماه شب|t:moon
1|یک|t:number-1
2|دو|t:number-2
3|سه|t:number-3
4|چهار|t:number-4
5|پنج|t:number-5
6|شش|t:number-6
7|هفت|t:number-7
8|هشت|t:number-8
9|نه|t:number-9
10|ده|t:number-10
'''
FONT = base64.b64encode((ROOT / 'ui/display.woff2').read_bytes()).decode()
SIZE = {2: 13, 3: 10, 4: 8.4, 5: 7.4}  # by the number of letters
# From three letters on they are drawn as wide as the frame allows.
def lines(t): return [(n, w, s) for n, w, s in (l.split('|') for l in t.strip().splitlines())]
PACKS = {'games': lines(GAMES), 'apps': lines(APPS), 'signs': lines(SIGNS)}

def fetch(d):
    d.mkdir(parents=True, exist_ok=True)
    if not (d / 'papirus').exists():
        t = d / 'papirus.tgz'; urllib.request.urlretrieve(PAPIRUS, t); (d / 'papirus').mkdir()
        with tarfile.open(t) as z:
            for m in z:
                if '/Papirus/64x64/apps/' not in m.name or not (m.isfile() or m.issym()): continue
                n = d / 'papirus' / Path(m.name).name
                n.write_bytes(z.extractfile(m).read() if m.isfile() else b'-> ' + Path(m.linkname).name.encode())
        t.unlink()
    for p in NPM.values():
        if (d / (p + '.json')).exists(): continue
        info = json.load(urllib.request.urlopen(f'https://registry.npmjs.org/@iconify-json/{p}/latest'))
        with tarfile.open(fileobj=io.BytesIO(urllib.request.urlopen(info['dist']['tarball']).read())) as z: (d / (p + '.json')).write_bytes(z.extractfile('package/icons.json').read())

def drawing(d, sets, src):
    """One icon as a picture for the page, and how large it stands in its cell."""
    k, _, name = src.partition(':')
    if k == 'x':
        # The letters are as wide as the frame allows, in the font of the headings.
        return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28" width="224" height="224"><style>@font-face{{font-family:D;src:url(data:font/woff2;base64,{FONT});font-weight:200 900}}</style><rect x="1.4" y="1.4" width="25.2" height="25.2" rx="5" fill="none" stroke="#fff" stroke-width="1.6"/><text x="14" y="{14 + SIZE[len(name)] * .355}" text-anchor="middle" font-family="D" font-weight="700" font-size="{SIZE[len(name)]}" fill="#fff"{' textLength="19.5" lengthAdjust="spacingAndGlyphs"' if len(name) > 2 else ""}>{name}</text></svg>', 28
    if k == 'p':
        t = (d / 'papirus' / (name + '.svg')).read_text()
        while t.startswith('-> '): t = (d / 'papirus' / t[3:]).read_text()
        return t, 0
    s = sets[k]; i = s['icons'].get(name) or s['icons'][s['aliases'][name]['parent']]; body = i['body']
    # Lines are equally thick, whatever they were drawn on.
    if k == 'a': body = f'<g stroke-width="2.7">{re.sub(r'stroke-width="[^"]*"', '', body)}</g>'
    w, h = i.get('width', s.get('width', 16)), i.get('height', s.get('height', 16))
    return f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="{i.get("left", 0)} {i.get("top", 0)} {w} {h}" width="{w * 8}" height="{h * 8}">{body.replace("currentColor", "#fff")}</svg>', {'a': 28, 'b': 22, 't': 28, 'l': 28}[k]

# Draws the cells. A coloured picture is measured first: the colour just inside its edge is the background, and how far a point is from it says how
# much of the shape is there.
DRAW = '''async ([l, cols]) => {
  const c = document.createElement('canvas'); c.width = cols * 32; c.height = Math.ceil(l.length / cols) * 32; const x = c.getContext('2d'); x.imageSmoothingQuality = 'high';
  for (const [n, [u, side]] of l.entries()) {
    const i = new Image(); i.src = u; await i.decode(); const X = n % cols * 32, Y = Math.floor(n / cols) * 32;
    if (side) { const k = Math.min(side / i.width, side / i.height), w = i.width * k, h = i.height * k; x.drawImage(i, X + (32 - w) / 2, Y + (32 - h) / 2, w, h); continue; }
    const N = 256, o = document.createElement('canvas'); o.width = o.height = N; const q = o.getContext('2d'); q.drawImage(i, 0, 0, N, N); const m = q.getImageData(0, 0, N, N), p = m.data, at = (a, b) => (b * N + a) * 4, full = k => p[k + 3] > 200;
    let x0 = N, x1 = 0, y0 = N, y1 = 0, area = 0; for (let b = 0; b < N; b++) for (let a = 0; a < N; a++) if (full(at(a, b))) { area++; x0 = Math.min(x0, a); x1 = Math.max(x1, a); y0 = Math.min(y0, b); y1 = Math.max(y1, b); }
    // The colour most seen in a thin ring inside the edge.
    const seen = {}; for (let b = y0; b <= y1; b += 2) for (let a = x0; a <= x1; a += 2) { const k = at(a, b); if (!full(k)) continue; const r = 16; let edge = false; for (const [e, f] of [[-r, 0], [r, 0], [0, -r], [0, r]]) { const A = a + e, B = b + f; if (A < 0 || B < 0 || A >= N || B >= N || !full(at(A, B))) edge = true; } if (edge) { const g = [p[k] >> 4, p[k + 1] >> 4, p[k + 2] >> 4].join(); (seen[g] ??= [0, 0, 0, 0])[0]++; seen[g][1] += p[k]; seen[g][2] += p[k + 1]; seen[g][3] += p[k + 2]; } }
    const top = Object.values(seen).sort((a, b) => b[0] - a[0])[0], bg = top.slice(1).map(v => v / top[0]), tile = area / ((x1 - x0 + 1) * (y1 - y0 + 1)) > .7, d = new Float32Array(N * N); let most = 0;
    for (let k = 0; k < N * N; k++) { const j = k * 4; if (p[j + 3] < 8) continue; const v = tile ? Math.hypot((p[j] - bg[0]) * .55, (p[j + 1] - bg[1]) * .77, (p[j + 2] - bg[2]) * .33) : 90 + p[j] * .3 + p[j + 1] * .59 + p[j + 2] * .11; d[k] = v * p[j + 3] / 255; }
    const s = [...d].filter(v => v > 6).sort((a, b) => a - b); most = s[Math.floor(s.length * .9)] || 1; let a0 = N, a1 = 0, b0 = N, b1 = 0;
    for (let k = 0; k < N * N; k++) { const v = Math.max(0, Math.min(1, (d[k] / most - .22) / .6)), j = k * 4; p[j] = p[j + 1] = p[j + 2] = 255; p[j + 3] = v * 255; if (v > .3) { const a = k % N, b = Math.floor(k / N); a0 = Math.min(a0, a); a1 = Math.max(a1, a); b0 = Math.min(b0, b); b1 = Math.max(b1, b); } }
    q.putImageData(m, 0, 0); const w = a1 - a0 + 1, h = b1 - b0 + 1, k = 25 / Math.max(w, h); x.drawImage(o, a0, b0, w, h, X + (32 - w * k) / 2, Y + (32 - h * k) / 2, w * k, h * k);
  }
  return c.toDataURL('image/png').split(',')[1];
}'''

async def main(d, look):
    from playwright.async_api import async_playwright
    fetch(d); sets = {k: json.loads((d / (p + '.json')).read_text()) for k, p in NPM.items()}; out = {}
    async with async_playwright() as p:
        b = await p.chromium.launch(); g = await b.new_page(device_scale_factor=1)
        for name, l in PACKS.items():
            assert len({n for n, *_ in l}) == len(l), 'a name twice'; cells = []
            for n, _, src in l: t, side = drawing(d, sets, src); cells.append(['data:image/svg+xml;base64,' + base64.b64encode(t.encode()).decode(), side])
            out[name] = {'cols': COLS, 'icons': [[n, w] for n, w, _ in l], 'sheet': await g.evaluate(DRAW, [cells, COLS])}
            (ROOT / 'packs').mkdir(exist_ok=True); (ROOT / 'packs' / (name + '.json')).write_text(json.dumps(out[name], ensure_ascii=False, separators=(',', ':')) + '\n'); print(name, len(l), len(out[name]['sheet']))
        if look:
            await g.set_viewport_size({'width': COLS * 64, 'height': 900}); await g.set_content('<body style="margin:0;background:#070a09">' + ''.join(f'<img style="display:block;width:{COLS * 64}px;margin-bottom:20px" src="data:image/png;base64,{v["sheet"]}">' for v in out.values())); await g.screenshot(path=look, full_page=True)
        await b.close()
if __name__ == '__main__': asyncio.run(main(Path(sys.argv[1]), sys.argv[2] if len(sys.argv) > 2 else ''))
