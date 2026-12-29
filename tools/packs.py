"""Draws the icon packs an admin can choose from for channels, groups and the server: `packs/*.json`, one file each.

    python3 tools/packs.py <folder>     fetches the sources into the folder (about 60 MB, once) and writes the packs
    python3 tools/packs.py <folder> look.png     also one picture of everything, to look at

Run it by hand, never in Actions. Needs Playwright. The app has none of this inside: it asks for a pack in the `main` branch when an admin
opens it (`core/src/packs.rs`), so a new icon reaches everybody without an update. The order may change; nothing remembers a place in it.
Every icon is 32 x 32, which is what a server takes, in one sheet of `COLS` columns. Where they come from stands in `packs/README.md`.

A line is: name | other words to find it by, `_` inside one of several words | source. Sources: `p:` Papirus, `a:colour:` Arcticons, `b:colour:` theSVG (both one colour, drawn
white on a tile), `e:` Fluent Emoji."""
import asyncio, base64, io, json, re, subprocess, sys, tarfile, urllib.request
from pathlib import Path

ROOT, COLS, CELL = Path(__file__).resolve().parent.parent, 24, 32
PAPIRUS = 'https://codeload.github.com/PapirusDevelopmentTeam/papirus-icon-theme/tar.gz/refs/heads/master'
NPM = {'a': 'arcticons', 'b': 'thesvg', 'e': 'fluent-emoji-flat'}

GAMES = '''
Counter-Strike 2|cs2 csgo cs_go کانتر سی‌اس counter_strike|p:csgo
Counter-Strike 1.6|cs_1.6 کانتر|p:cs
Counter-Strike: Source|css کانتر_سورس|p:css
Dota 2|dota دوتا|p:dota2
Valorant|val ولورانت والورانت|b:ff4655:valorant
League of Legends|lol لول لیگ_آو_لجندز|p:league-of-legends
Fortnite|فورتنایت|b:6b3fd4:fortnite
PUBG|battlegrounds پابجی|b:d98a00:pubg
PUBG Mobile|پابجی_موبایل|a:c98a1a:pubg-mobile
Apex Legends|ایپکس اپکس apex|a:cd3333:apex-legends
Overwatch|ow اورواچ|p:overwatch
Rainbow Six Siege|r6 rainbow رینبو_سیج rainbow_six siege|a:3a4a5c:rainbow-six-mobile
Call of Duty|cod کالاف کال_آف_دیوتی|p:call-of-duty
Call of Duty: Warzone|cod warzone وارزون کالاف warzone|a:4d7a2f:cod-warzone
Call of Duty 2|cod2 کالاف|p:call-of-duty-2
Rocket League|rl راکت_لیگ|p:rocket-league
Minecraft|mc ماینکرفت|p:minecraft
Grand Theft Auto V|gta_5 gta_v جی_تی_ای gta gta5 gtav|p:gta-5
FiveM|gta_rp فایوام رول_پلی|b:f40552:fivem
GTA: San Andreas|gta_sa سن_آندریاس جی_تی_ای san_andreas|a:d07a12:gta-sa
GTA: Vice City|gta_vc وایس_سیتی جی_تی_ای vice_city|p:gta-vice-city
GTA III|gta_3 جی_تی_ای|p:gta-3
Red Dead Redemption|rdr رد_دد red_dead rdr2|a:b3130f:red-dead-redemption
Rust|راست|p:rust
ARK: Survival|ark آرک ark|a:1f7f8c:ark-survival
Among Us|امانگ_آس|p:among-us
Fall Guys|فال_گایز|p:fall-guys
Stumble Guys|استامبل_گایز|a:2f8fe0:stumble-guys
Roblox|روبلاکس|b:2a5bd7:roblox
Genshin Impact|گنشین genshin|a:4a78b5:genshin-impact
Honkai: Star Rail|hsr هونکای honkai star_rail|a:5a4fa8:honkai-star-rail
Zenless Zone Zero|zzz زنلس|a:2b2b2b:zenless-zone-zero
Wuthering Waves|wuwa ووترینگ|a:2d6470:wuthering-waves
Hearthstone|هارت_استون|a:b5781e:hearthstone
Diablo|دیابلو|p:Diablo
Diablo II|دیابلو|p:diablo-2
Diablo Immortal|دیابلو|a:7e1616:diablo-immortal
Destiny 2|دستینی destiny|a:3f4a54:destiny-2
World of Tanks|wot تانک wot|p:world-of-tanks
War Thunder|wt وار_تاندر|p:war-thunder
Warframe|وارفریم|p:warframe
Cyberpunk 2077|سایبرپانک cyberpunk|p:cyberpunk-2077
The Witcher 3|ویچر witcher witcher_3|p:the-witcher-3
The Witcher 2|ویچر witcher_2|p:the-witcher-2
Skyrim|elder_scrolls اسکایریم|p:the-elder-scrolls-v-skyrim
Hollow Knight|هالو_نایت|p:hollow-knight
Silksong|hollow_knight هالو_نایت|p:silksong
Terraria|تراریا|p:terraria
Stardew Valley|استاردو stardew|p:stardew-valley
Valheim|والهایم|p:valheim
Phasmophobia|فاسموفوبیا روح|p:phasmophobia
Project Zomboid|zomboid زامبوید zomboid|p:project-zomboid
Left 4 Dead 2|l4d2 لفت_فور_دد left_4_dead_2|p:l4d2
Left 4 Dead|l4d لفت_فور_دد|p:l4d
Team Fortress 2|tf2 تیم_فورترس team_fortress|p:team-fortress2
Garry's Mod|gmod گریز_ماد|p:garrysmod
Half-Life|هاف_لایف|p:half-life
Half-Life 2|هاف_لایف|p:half-life2
Half-Life: Alyx|هاف_لایف|p:half-life-alyx
Portal|پورتال|p:portal
Portal 2|پورتال|p:portal2
Payday 2|پی_دی|p:payday2
Killing Floor|کیلینگ_فلور|p:killing-floor
Insurgency|اینسرجنسی|p:insurgency
Unturned|آنترند|p:unturned
Don't Starve Together|dst دونت_استارو dont_starve|p:dont-starve-together
Dying Light|داینگ_لایت|p:dying-light
Dead Island|دد_آیلند|p:dead-island
Borderlands 2|بوردرلندز|p:borderlands-2
Borderlands|بوردرلندز|p:borderlands
BioShock Infinite|بایوشاک|p:bioshock-infinite
Doom||p:doom
Doom Eternal||p:doom-eternal
Quake III|کوییک quake|p:quake3
Metro 2033|مترو|p:metro-2033-redux
Tomb Raider|تام_ریدر لارا|p:tomb-raider
Tekken 7|تیکن tekken|p:tekken-7
Mortal Kombat|mk مورتال_کمبت|a:b8860b:mortal-kombat
Dead or Alive 6||p:dead-or-alive-6
Skullgirls||p:skullgirls
Brawlhalla|براولهالا|a:c2342c:brawlhalla
Forza Horizon 5|فورزا forza|p:forza-horizon-5
Asphalt|آسفالت|a:d9480f:asphalt-9
F1|formula فرمول_یک|p:f1-2017
DiRT Rally|رالی|p:dirt-rally
BeamNG.drive|بیم|p:beamng-drive
Euro Truck Simulator 2|ets2 یورو_تراک کامیون euro_truck ets|p:euro-truck-simulator-2
American Truck Simulator|ats کامیون|p:american-truck-simulator
Cities: Skylines|سیتیز شهر|p:cities-skylines
Cities: Skylines II|سیتیز شهر|p:cities-skylines-2
The Sims 4|سیمز sims|p:the-sims-4
EA Sports FC|fifa فیفا فوتبال ea_fc fc fc25 fc26|a:0f6b3a:ea-sports-fc-companion
eFootball|pes پی_اس فوتبال|a:1c36c9:efootball
NBA 2K|بسکتبال|a:c8102e:nba-2k-mobile
Age of Empires II|aoe عصر_امپراتوری age_of_empires|p:age-of-empires-2
Civilization VI|civ سیویلیزیشن تمدن civilization|p:civilization6
Civilization V|civ سیویلیزیشن تمدن|p:civilization5
Company of Heroes 2|coh|p:company-of-heroes-2
Total War|توتال_وار|p:total-war
Heroes of Newerth|hon|p:heroesofnewerth
Dota Underlords|دوتا|p:dota-underlords
Crusader Kings|ck2|p:crusader-kings-2
Europa Universalis IV|eu4|p:europa-universalis-IV
Stellaris|استلاریس|p:stellaris
Northgard||p:northgard
XCOM 2|ایکس_کام|p:xcom-2
RimWorld|ریم_ورلد|p:rimworld
Factorio|فکتوریو کارخونه|p:factorio
Satisfactory|ستیسفکتوری کارخونه|p:satisfactory
Space Engineers|فضا|p:space-engineers
No Man's Sky|nms فضا no_mans_sky|p:no-mans-sky
Kerbal Space Program|ksp فضا|p:kerbal-space-program
Barotrauma|زیردریایی|p:barotrauma
Oxygen Not Included|oni|p:oxygen-not-included
Prison Architect|زندان|p:prison-architect
Black Desert|bdo بلک_دزرت|p:black-desert
Albion Online|آلبیون|a:8a5a2b:albion-online
RuneScape|osrs رون_اسکیپ|a:7a5a1a:runescape
EVE|ایو فضا|a:24425c:eve-echoes
Dead Cells|دد_سلز|p:dead-cells
Cuphead|کاپ_هد|p:cuphead
Slay the Spire||p:slay-the-spire
Enter the Gungeon||p:enter-the-gungeon
The Binding of Isaac|isaac آیزاک|p:the-binding-of-isaac-rebirth
Undertale|آندرتیل|p:undertale
Deltarune|دلتارون|p:deltarune
Celeste||p:celeste
Limbo|لیمبو|p:limbo
Overcooked|اورکوکد آشپزی|p:overcooked
Overcooked 2|اورکوکد آشپزی|p:overcooked2
Castle Crashers||p:castle-crashers
Worms|کرم|p:worms
Crab Game|خرچنگ|p:crab-game
Muck||p:muck
Barony||p:barony
Robocraft||p:robocraft
Besiege||p:besiege
Slime Rancher||p:slime-rancher
Tabletop Simulator|tts رومیزی|p:tabletop-simulator
Totally Accurate Battle Simulator|tabs|p:totally-accurate-battle-simulator
Beat Saber|vr بیت_سیبر|p:beat-saber
osu!|اسو|p:osu
Muse Dash||p:muse-dash
A Dance of Fire and Ice|adofai|p:a-dance-of-fire-and-ice
Geometry Dash|gd جئومتری_دش|a:1f8f3a:geometry-dash
Clash of Clans|coc کلش clash|a:c77a16:clash-of-clans
Clash Royale|کلش_رویال|a:2b62c4:clash-royale
Brawl Stars|براول_استارز brawl|a:e0a010:brawlstars
Squad Busters|اسکواد_باسترز|a:7a3fd0:squad-busters
Mobile Legends|mlbb موبایل_لجندز|a:27408b:mobile-legends-bang-bang
Wild Rift|lol لول_موبایل|a:0e6f86:wild-rift
Arena of Valor|aov|a:8a6414:arena-of-valor
Free Fire|فری_فایر|a:e05a00:free-fire
Standoff 2|استندآف standoff|a:d0701a:standoff
Critical Ops|کریتیکال_آپس|a:2c3e50:critical-ops
Delta Force|دلتا_فورس|a:0f8a5f:delta-force
Farlight 84|فارلایت|a:e0522d:farlight-84
Shadow Fight|شادو_فایت|a:8c1c13:shadow-fight-3
Pokémon GO|pokemon پوکمون pokemon_go|a:c62828:pokemon-go
Arknights|آرکنایتس|a:2f3b45:arknights
Blue Archive|بلو_آرکایو|a:2391d6:blue-archive
Azur Lane||a:2e5fa3:azur-lane
Soul Knight|سول_نایت|a:5b3a8c:soul-knight
Yu-Gi-Oh!|یوگی|a:6b1f2a:yu-gi-oh
Gwent|گوئنت|a:4a2020:gwent
Angry Birds|انگری_بردز|a:c4201d:angry-birds
Plants vs. Zombies|pvz زامبی|a:4d8b31:plants-vs-zombies
Subway Surfers|ساب‌وی|a:1f8ec9:subwaysurf
Uno|اونو|a:d32f2f:uno
8 Ball Pool|بیلیارد|a:14532d:8-ball-pool
Plato|پلاتو|a:4b3bb8:plato
Lichess|chess شطرنج|a:4a4a4a:lichess
Alan Wake|آلن_ویک|p:alan-wake
Alien: Isolation|ایلین|p:alien-isolation
Outlast|اوت_لست|p:outlast
Amnesia|ترسناک|p:amnesia-the-dark-descent
Life Is Strange|لایف_ایز_استرنج|p:life-is-strange
The Stanley Parable||p:the-stanley-parable
Baba Is You||p:baba-is-you
Spec Ops: The Line||p:spec-ops-the-line
Assassin's Creed|ac اساسین|a:5a5a5a:assassins-creed
Trackmania|ترک_مانیا|p:trackmania-nations-forever
X-Plane|پرواز هواپیما|p:x-plane
Toribash||p:toribash
Teeworlds||p:teeworlds
Xonotic||p:xonotic
Battle for Wesnoth||p:wesnoth
OpenTTD||p:openttd
'''
APPS = '''
Steam|استیم|p:steam
Epic Games|اپیک|p:epic-games
Riot Games|رایوت|b:d32936:riot-games
Battle.net|blizzard بلیزارد battlenet|a:148eff:battlenet
Ubisoft|uplay یوبی_سافت|b:2b2b2b:ubisoft
EA|ای_ای|b:ff4747:ea
Rockstar Games|راک_استار|b:d98e00:rockstar-games
PlayStation|ps5 ps4 پلی_استیشن|b:0070d1:playstation
Xbox|ایکس_باکس|a:107c10:xbox
Nintendo Switch|نینتندو_سوییچ|a:e60012:nintendo-switch-online
Discord|دیسکورد|p:discord
Twitch|توییچ|b:9146ff:twitch
Kick|کیک|b:1f9d0a:kick
YouTube|یوتیوب|b:ff0000:youtube
Aparat|آپارات|b:ed145b:aparat
OBS|stream استریم|p:obs
Spotify|اسپاتیفای|p:spotify
SoundCloud|ساندکلاد|b:ff5500:soundcloud
Apple Music|اپل_موزیک|b:fa2d48:apple-music
Netflix|نتفلیکس فیلم|b:c1070f:netflix
Crunchyroll|anime انیمه کرانچی_رول|b:f47521:crunchyroll
Telegram|تلگرام|p:telegram
WhatsApp|واتساپ|p:whatsapp
Instagram|اینستاگرام اینستا|p:instagram
TikTok|تیک_تاک|b:111111:tiktok
X|twitter توییتر|b:111111:x
Reddit|ردیت|b:ff4500:reddit
Facebook|فیسبوک|b:0866ff:facebook
GitHub|گیت_هاب|b:24292f:github
Patreon|پترئون|b:111111:patreon
Chrome|کروم|p:google-chrome
'''
SIGNS = '''
Music|موزیک آهنگ|musical-notes
Headphones|هدفون|headphone
Microphone|میکروفون|microphone
Studio|ضبط استودیو|studio-microphone
Radio|رادیو|radio
Loud|speaker talk صدا گفتگو|speaker-high-volume
Muted|silent ساکت بی‌صدا|muted-speaker
Asleep|afk sleep خواب|sleeping-face
Zzz|afk sleep خواب|zzz
Bed|afk خواب تخت|bed
Hourglass|wait waiting انتظار صبر|hourglass-not-done
Coffee|break lobby قهوه استراحت|hot-beverage
Lobby|home house خونه لابی|house
Door|entrance ورودی در|door
Wave|welcome hello سلام خوش_اومدی|waving-hand
People|friends squad دوستا اکیپ|busts-in-silhouette
Talk|chat گپ چت|speech-balloon
Controller|game بازی دسته|video-game
Joystick|game بازی|joystick
Die|dice تاس|game-die
Chess|شطرنج|chess-pawn
Cards|joker ورق پاسور حکم|joker
Swords|pvp war جنگ|crossed-swords
Dagger|خنجر|dagger
Bow|کمان|bow-and-arrow
Shield|guard clan سپر کلن|shield
Bomb|بمب|bomb
Target|aim هدف|bullseye
Skull|جمجمه|skull
Pirates|دزد_دریایی|skull-and-crossbones
Ghost|horror روح ترسناک|ghost
Alien|فضایی|alien
Robot|bot ربات بات|robot
Ninja|نینجا|ninja
Wizard|mage جادوگر|man-mage
Detective|mafia کارآگاه مافیا|detective
Police|پلیس|police-officer
Dragon|اژدها|dragon-face
Wolf|گرگ|wolf
Lion|شیر|lion
Fox|روباه|fox
Bear|خرس|bear
Eagle|عقاب|eagle
Shark|کوسه|shark
Cat|گربه|cat
Dog|سگ|dog
Penguin|پنگوئن|penguin
Octopus|sea هشت‌پا دریا|octopus
Unicorn|تک‌شاخ|unicorn
Crown|owner admin تاج مالک مدیر|crown
Star|vip ستاره|star
Bright star|vip ستاره|glowing-star
Diamond|vip الماس|gem-stone
Trophy|cup tournament جام مسابقه|trophy
First|rank رتبه یک طلا|1st-place-medal
Second|rank رتبه دو نقره|2nd-place-medal
Third|rank رتبه سه برنز|3rd-place-medal
Hundred|صد|hundred-points
Muscle|زور قوی|flexed-biceps
Fire|hot آتیش|fire
Lightning|fast برق سریع|high-voltage
Snowflake|یخ برف|snowflake
Explosion|انفجار|collision
Rocket|موشک|rocket
Airplane|travel هواپیما سفر|airplane
Racing car|ماشین|racing-car
Motorcycle|موتور|motorcycle
Football|soccer فوتبال|soccer-ball
Basketball|بسکتبال|basketball
Checkered flag|race مسابقه پایان|chequered-flag
Lock|private خصوصی قفل|locked
Open lock|public عمومی باز|unlocked
Key|کلید|key
Money|پول|money-bag
Gift|هدیه|wrapped-gift
Party|مهمونی جشن|party-popper
Cake|birthday تولد کیک|birthday-cake
Red heart|قلب|red-heart
Green heart|قلب|green-heart
Blue heart|قلب|blue-heart
Purple heart|قلب|purple-heart
Flower|rose گل رز|rose
Blossom|شکوفه|cherry-blossom
Clover|luck شانس|four-leaf-clover
Sprout|newcomer تازه‌وارد|seedling
Pizza|پیتزا|pizza
Burger|همبرگر|hamburger
Popcorn|movie فیلم پاپ‌کورن|popcorn
Film|movie فیلم سینما|clapper-board
Television|تلویزیون|television
Camera|عکس دوربین|camera
Art|هنر نقاشی|artist-palette
Theatre|roleplay rp نمایش رول_پلی|performing-arts
Guitar|گیتار|guitar
Piano|پیانو|musical-keyboard
Drum|درام|drum
Books|study درس کتاب|books
School|study مدرسه دانشگاه درس|graduation-cap
Work|office کار|briefcase
Laptop|computer کامپیوتر برنامه‌نویسی|laptop
Pencil|نوشتن|pencil
Note|rules قوانین یادداشت|memo
Pin|سنجاق مهم|pushpin
Bell|news خبر زنگ|bell
Megaphone|announcement اطلاعیه خبر|megaphone
Information|help کمک راهنما|information
Question|help سؤال کمک|red-question-mark
Tools|support پشتیبانی ابزار|hammer-and-wrench
Gear|settings تنظیمات|gear
Test|آزمایش|test-tube
Idea|ایده|light-bulb
Search|جستجو|magnifying-glass-tilted-left
Warning|هشدار|warning
Forbidden|no_entry ممنوع|no-entry
Check|تیک|check-mark-button
Cross|ضربدر|cross-mark
New|تازه جدید|new-button
Free|رایگان|free-button
Versus|vs match مسابقه|vs-button
Up|parent بالا|top-arrow
Castle|قلعه|castle
Tent|camp چادر کمپ|tent
Mountain|کوه|mountain
Volcano|آتشفشان|volcano
Map|نقشه|world-map
Globe|world دنیا زمین|globe-showing-europe-africa
Sun|day خورشید روز|sun
Moon|night ماه شب|crescent-moon
Red|قرمز|red-circle
Orange|نارنجی|orange-circle
Yellow|زرد|yellow-circle
Green|سبز|green-circle
Blue|آبی|blue-circle
Purple|بنفش|purple-circle
White|سفید|white-circle
Black|سیاه|black-circle
1|یک|keycap-1
2|دو|keycap-2
3|سه|keycap-3
4|چهار|keycap-4
5|پنج|keycap-5
6|شش|keycap-6
7|هفت|keycap-7
8|هشت|keycap-8
9|نه|keycap-9
10|ده|keycap-10
'''
def lines(t, kind=''): return [(n, w, kind + s) for n, w, s in (l.split('|') for l in t.strip().splitlines())]
PACKS = {'games': lines(GAMES), 'apps': lines(APPS), 'signs': lines(SIGNS, 'e:')}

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
    """One icon as a picture for the page, and how it is laid into its cell."""
    k, _, rest = src.partition(':')
    if k == 'p':
        t = (d / 'papirus' / (rest + '.svg')).read_text()
        while t.startswith('-> '): t = (d / 'papirus' / t[3:]).read_text()
        return t, None
    tile = None
    if k in 'ab': tile, _, rest = rest.partition(':')
    s = sets[k]; i = s['icons'].get(rest) or s['icons'][s['aliases'][rest]['parent']]; body = i['body']
    if k == 'a': body = re.sub(r'stroke-width="[^"]*"', '', body); body = f'<g stroke-width="2.6">{body}</g>'
    if tile: body = body.replace('currentColor', '#fff')
    w, h = i.get('width', s.get('width', 16)), i.get('height', s.get('height', 16))
    return f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="{i.get("left", 0)} {i.get("top", 0)} {w} {h}" width="{w}" height="{h}">{body}</svg>', (tile, 28 if k == 'a' else 20) if tile else None

# Everything is there; what is nearly black gets a light tile, or it could not be seen in a dark list.
DARK = '''async dark => { await Promise.all([...document.images].map(i => i.decode())); if (dark) for (const i of document.images) {
  const c = Object.assign(document.createElement('canvas'), { width: 32, height: 32 }), x = c.getContext('2d'); x.drawImage(i, 0, 0, 32, 32); const p = x.getImageData(0, 0, 32, 32).data; let n = 0, low = 0;
  for (let k = 0; k < p.length; k += 4) if (p[k + 3] > 128) { n++; if (p[k] * .3 + p[k + 1] * .59 + p[k + 2] * .11 < 64) low++; } if (low / n > .45) { i.parentNode.style.background = '#e4dff0'; i.style.width = i.style.height = '26px'; } } }'''

async def main(d, look):
    from playwright.async_api import async_playwright
    fetch(d); sets = {k: json.loads((d / (p + '.json')).read_text()) for k, p in NPM.items()}; out = {}
    async with async_playwright() as p:
        b = await p.chromium.launch(); g = await b.new_page(device_scale_factor=1)
        for name, l in PACKS.items():
            assert len({n for n, *_ in l}) == len(l), 'a name twice'; cells = []
            for n, _, src in l:
                t, tile = drawing(d, sets, src); u = 'data:image/svg+xml;base64,' + base64.b64encode(t.encode()).decode(); m = tile[1] if tile else 30
                cells.append(f'<div style="background:{"#" + tile[0] if tile else "none"}"><img src="{u}" style="width:{m}px;height:{m}px"></div>')
            await g.set_content(f'<style>body{{margin:0;display:grid;grid-template-columns:repeat({COLS},{CELL}px);grid-auto-rows:{CELL}px;align-content:start}}div{{width:{CELL}px;height:{CELL}px;display:grid;place-items:center;border-radius:7px}}img{{object-fit:contain}}</style>' + ''.join(cells))
            await g.evaluate(DARK, name == 'signs'); rows = -(-len(l) // COLS)
            png = await g.screenshot(omit_background=True, clip={'x': 0, 'y': 0, 'width': COLS * CELL, 'height': rows * CELL})
            out[name] = {'cols': COLS, 'icons': [[n, w] for n, w, _ in l], 'sheet': base64.b64encode(png).decode()}
            (ROOT / 'packs').mkdir(exist_ok=True); (ROOT / 'packs' / (name + '.json')).write_text(json.dumps(out[name], ensure_ascii=False, separators=(',', ':')) + '\n'); print(name, len(l), len(png))
        if look:
            await g.set_viewport_size({'width': 24 * 64, 'height': 900}); await g.set_content('<body style="margin:0;background:#15181a">' + ''.join(f'<img style="display:block;width:{COLS * 64}px;margin-bottom:20px" src="data:image/png;base64,{v["sheet"]}">' for v in out.values())); await g.screenshot(path=look, full_page=True)
        await b.close()
if __name__ == '__main__': asyncio.run(main(Path(sys.argv[1]), sys.argv[2] if len(sys.argv) > 2 else ''))
