"""Draws the icon packs an admin can choose from for channels, groups and the server: `packs/*.json`, one file each.

    python3 tools/packs.py <folder>     fetches the sources into the folder (about 60 MB, once) and writes the packs
    python3 tools/packs.py <folder> look.png     also one picture of everything, to look at

Run it by hand, never in Actions. Needs Playwright. The app has none of this inside: it asks for a pack in the `main` branch when an admin
opens it (`core/src/packs.rs`), so a new icon reaches everybody without an update. The order may change; nothing remembers a place in it.
Three sets (`SETS`). The first has one look: every icon is a single colour, so the app can draw it in the colour of its theme (`inkOf` in
`ui/looks.js`); other clients see it white on a dark tile. Its sheets hold only the shapes, white on nothing. The other sets keep their colours.
A sheet has 32 x 32 for each icon, which is what a server takes, in `COLS` columns.
Where they come from stands in `packs/README.md`.

A line is: name | other words to find it by, `_` inside one of several words | source. Sources: `a:` Arcticons, `b:` theSVG, `t:` Tabler,
`l:` Lucide, `e:` Fluent Emoji, `c:` Circle Flags, `p:` Papirus, whose pictures are coloured: in the first set what stands out from their background becomes the shape (look at the picture
afterwards); `x:` letters in a frame, for a game whose logo is in none of the sets.
A colour in front of the name (`t:c98a00:crown`) puts it on a tile of that colour."""
import asyncio, base64, io, json, re, subprocess, sys, tarfile, urllib.request
from pathlib import Path

ROOT, COLS, CELL = Path(__file__).resolve().parent.parent, 24, 32
PAPIRUS = 'https://codeload.github.com/PapirusDevelopmentTeam/papirus-icon-theme/tar.gz/refs/heads/master'
NPM = {'a': 'arcticons', 'b': 'thesvg', 't': 'tabler', 'l': 'lucide', 'e': 'fluent-emoji-flat', 'c': 'circle-flags'}
# Names and groups of the emoji, and the names of countries in both languages.
DATA = {'emoji.json': ('unicode-emoji-json', 'data-by-group.json'), 'words-fa.json': ('cldr-annotations-full', 'annotations/fa/annotations.json'), 'words-en.json': ('cldr-annotations-full', 'annotations/en/annotations.json'), 'lands-fa.json': ('cldr-localenames-full', 'main/fa/territories.json'), 'lands-en.json': ('cldr-localenames-full', 'main/en/territories.json')}

GAMES = '''
Counter-Strike 2|cs2 csgo cs_go کانتر سی‌اس counter_strike cs cs_1.6 css سی_اس سی_اس_گو counterstrike|b:counter-strike
Dota 2|dota دوتا|b:dota-2
Valorant|val ولورانت والورانت|b:valorant
League of Legends|lol لول لیگ_آو_لجندز لیگ_آف_لجندز|b:league-of-legends
Fortnite|فورتنایت|a:fortnite
PUBG|battlegrounds پابجی|a:pubg
PUBG Mobile|پابجی_موبایل|a:pubg-mobile
Apex Legends|ایپکس اپکس apex|a:apex-legends
Overwatch|ow اورواچ|p:overwatch
Rainbow Six Siege|r6 rainbow رینبو رینبو_سیکس رینبو_سیج rainbow_six siege|a:rainbow-six-mobile
Call of Duty|cod کالاف کال_آف_دیوتی black_ops modern_warfare mw3 بلک_اپس|a:call-of-duty
Call of Duty: Warzone|cod warzone وارزون کالاف warzone|a:cod-warzone
Rocket League|rl راکت_لیگ|a:rocket-league-sideswipe
Minecraft|mc ماینکرفت ماینکرافت ماین_کرفت ماین_کرافت|a:minecraft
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
Left 4 Dead 2|l4d2 l4d لفت_فور_دد left_4_dead left_4_dead_2|x:L4D2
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
XCOM 2|ایکس_کام|x:XC
RimWorld|ریم_ورلد|x:RIM
Factorio|فکتوریو|p:factorio
Satisfactory|ستیسفکتوری|p:satisfactory
Space Engineers||x:SE
No Man's Sky|nms no_mans_sky|a:no-mans-sky
Kerbal Space Program|ksp|x:KSP
Barotrauma||x:BT
Oxygen Not Included|oni|x:ONI
Black Desert|bdo بلک_دزرت|p:black-desert
Albion Online|آلبیون|a:albion-online
RuneScape|osrs رون_اسکیپ|a:runescape
EVE|ایو|a:eve-echoes
Dead Cells|دد_سلز|a:dead-cells
Cuphead|کاپ_هد|a:cuphead
Slay the Spire||a:slay-the-spire
Enter the Gungeon||a:enter-the-gungeon
The Binding of Isaac|isaac آیزاک|x:BOI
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
Elden Ring|الدن_رینگ|x:ER
Helldivers 2|helldivers هلدایورز|x:HD2
Sea of Thieves|sot سی_آو_تیوز|x:SoT
Dead by Daylight|dbd دد_بای_دیلایت|x:DBD
Path of Exile|poe path_of_exile_2|x:PoE
Baldur's Gate 3|bg3 baldurs_gate بالدورز|x:BG3
Monster Hunter|mhw مانستر_هانتر|x:MH
DayZ|دی_زد|x:DayZ
Arma|arma_3 arma_reforger آرما|x:AR
Squad (game)||x:SQD
Hell Let Loose|hll|x:HLL
Lethal Company|لیتال_کمپانی|x:LC
R.E.P.O.|repo ریپو|x:REPO
PEAK||x:PEAK
Palworld|پالورلد|x:PAL
Lost Ark|لاست_آرک|x:LA
StarCraft|sc2 استارکرفت|x:SC2
Star Citizen||x:SC
Smite||x:SMT
Need for Speed|nfs نید_فور_اسپید|x:NFS
Mafia (game)|مافیا_2|x:MAF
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
Loud|speaker صدا گفتگو|t:volume
Muted|silent ساکت بی‌صدا|t:volume-off
Asleep|afk sleep خواب|t:zzz
Bed|afk خواب تخت|t:bed
Hourglass|wait waiting انتظار صبر|t:hourglass
Coffee|break قهوه استراحت|t:coffee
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
Crown|owner admin ادمین تاج مالک مدیر|t:crown
Star|vip ستاره|t:star
Bright star|vip ستاره|t:stars
Diamond|vip الماس|t:diamond
Trophy|cup tournament جام مسابقه|t:trophy
First|rank رتبه اول طلا|t:medal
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
GAMES_COLOUR = '''
Counter-Strike 2|cs2 csgo cs_go کانتر سی‌اس counter_strike cs سی_اس سی_اس_گو counterstrike|p:csgo
Counter-Strike 1.6|cs_1.6 cs_16 کانتر_1.6|p:cs
Counter-Strike: Source|css cs_source کانتر_سورس|p:css
Dota 2||p:dota2
Valorant||b:ff4655:valorant
League of Legends||p:league-of-legends
Fortnite||b:6b3fd4:fortnite
PUBG||b:d98a00:pubg
PUBG Mobile||a:c98a1a:pubg-mobile
Apex Legends||a:cd3333:apex-legends
Overwatch||p:overwatch
Rainbow Six Siege||a:3a4a5c:rainbow-six-mobile
Call of Duty||p:call-of-duty
Call of Duty: Warzone||a:4d7a2f:cod-warzone
Call of Duty 2|cod2 کالاف|p:call-of-duty-2
Rocket League||p:rocket-league
Minecraft||p:minecraft
Grand Theft Auto V||p:gta-5
FiveM||b:f40552:fivem
GTA: San Andreas||a:d07a12:gta-sa
GTA: Vice City||p:gta-vice-city
GTA III||p:gta-3
Red Dead Redemption||a:b3130f:red-dead-redemption
Rust||p:rust
ARK: Survival||a:1f7f8c:ark-survival
Among Us||p:among-us
Fall Guys||p:fall-guys
Stumble Guys||a:2f8fe0:stumble-guys
Roblox||b:2a5bd7:roblox
Genshin Impact||a:4a78b5:genshin-impact
Honkai: Star Rail||a:5a4fa8:honkai-star-rail
Zenless Zone Zero||a:2b2b2b:zenless-zone-zero
Wuthering Waves||a:2d6470:wuthering-waves
Hearthstone||a:b5781e:hearthstone
Diablo||p:Diablo
Diablo II|دیابلو|p:diablo-2
Diablo Immortal|دیابلو|a:7e1616:diablo-immortal
Destiny 2||a:3f4a54:destiny-2
World of Tanks||p:world-of-tanks
War Thunder||p:war-thunder
Warframe||p:warframe
Cyberpunk 2077||p:cyberpunk-2077
The Witcher 3||p:the-witcher-3
The Witcher 2|ویچر witcher_2|p:the-witcher-2
Skyrim||p:the-elder-scrolls-v-skyrim
Hollow Knight||p:hollow-knight
Silksong||p:silksong
Terraria||p:terraria
Stardew Valley||p:stardew-valley
Valheim||p:valheim
Phasmophobia||p:phasmophobia
Project Zomboid||p:project-zomboid
Left 4 Dead 2||p:l4d2
Left 4 Dead|l4d لفت_فور_دد|p:l4d
Team Fortress 2||p:team-fortress2
Garry's Mod||p:garrysmod
Half-Life||p:half-life
Half-Life 2|هاف_لایف|p:half-life2
Half-Life: Alyx|هاف_لایف|p:half-life-alyx
Portal||p:portal
Portal 2|پورتال|p:portal2
Payday 2||p:payday2
Killing Floor||p:killing-floor
Insurgency||p:insurgency
Unturned||p:unturned
Don't Starve Together||p:dont-starve-together
Dying Light||p:dying-light
Dead Island||p:dead-island
Borderlands 2||p:borderlands-2
Borderlands|بوردرلندز|p:borderlands
BioShock Infinite||p:bioshock-infinite
Doom||p:doom
Doom Eternal||p:doom-eternal
Quake III||p:quake3
Metro 2033||p:metro-2033-redux
Tomb Raider||p:tomb-raider
Tekken 7||p:tekken-7
Mortal Kombat||a:b8860b:mortal-kombat
Dead or Alive 6||p:dead-or-alive-6
Skullgirls||p:skullgirls
Brawlhalla||a:c2342c:brawlhalla
Forza Horizon 5||p:forza-horizon-5
Asphalt||a:d9480f:asphalt-9
F1||p:f1-2017
DiRT Rally||p:dirt-rally
BeamNG.drive||p:beamng-drive
Euro Truck Simulator 2||p:euro-truck-simulator-2
American Truck Simulator|ats|p:american-truck-simulator
Cities: Skylines||p:cities-skylines
Cities: Skylines II|سیتیز|p:cities-skylines-2
The Sims 4||p:the-sims-4
EA Sports FC||a:0f6b3a:ea-sports-fc-companion
eFootball||a:1c36c9:efootball
NBA 2K||a:c8102e:nba-2k-mobile
Age of Empires II||p:age-of-empires-2
Civilization VI||p:civilization6
Civilization V|civ سیویلیزیشن|p:civilization5
Company of Heroes 2||p:company-of-heroes-2
Total War||p:total-war
Heroes of Newerth|hon|p:heroesofnewerth
Dota Underlords|دوتا|p:dota-underlords
Crusader Kings||p:crusader-kings-2
Europa Universalis IV||p:europa-universalis-IV
Stellaris||p:stellaris
Northgard||p:northgard
XCOM 2||p:xcom-2
RimWorld||p:rimworld
Factorio||p:factorio
Satisfactory||p:satisfactory
Space Engineers||p:space-engineers
No Man's Sky||p:no-mans-sky
Kerbal Space Program||p:kerbal-space-program
Barotrauma||p:barotrauma
Oxygen Not Included||p:oxygen-not-included
Prison Architect||p:prison-architect
Black Desert||p:black-desert
Albion Online||a:8a5a2b:albion-online
RuneScape||a:7a5a1a:runescape
EVE||a:24425c:eve-echoes
Dead Cells||p:dead-cells
Cuphead||p:cuphead
Slay the Spire||p:slay-the-spire
Enter the Gungeon||p:enter-the-gungeon
The Binding of Isaac||p:the-binding-of-isaac-rebirth
Undertale||p:undertale
Deltarune||p:deltarune
Celeste||p:celeste
Limbo||p:limbo
Overcooked||p:overcooked
Overcooked 2|اورکوکد|p:overcooked2
Castle Crashers||p:castle-crashers
Worms||p:worms
Crab Game||p:crab-game
Muck||p:muck
Barony||p:barony
Robocraft||p:robocraft
Besiege||p:besiege
Slime Rancher||p:slime-rancher
Tabletop Simulator||p:tabletop-simulator
Totally Accurate Battle Simulator||p:totally-accurate-battle-simulator
Beat Saber||p:beat-saber
osu!||p:osu
Muse Dash||p:muse-dash
A Dance of Fire and Ice||p:a-dance-of-fire-and-ice
Geometry Dash||a:1f8f3a:geometry-dash
Clash of Clans||a:c77a16:clash-of-clans
Clash Royale||a:2b62c4:clash-royale
Brawl Stars||a:e0a010:brawlstars
Squad Busters||a:7a3fd0:squad-busters
Mobile Legends||a:27408b:mobile-legends-bang-bang
Wild Rift||a:0e6f86:wild-rift
Arena of Valor||a:8a6414:arena-of-valor
Free Fire||a:e05a00:free-fire
Standoff 2||a:d0701a:standoff
Critical Ops||a:2c3e50:critical-ops
Delta Force||a:0f8a5f:delta-force
Farlight 84||a:e0522d:farlight-84
Shadow Fight||a:8c1c13:shadow-fight-3
Pokémon GO||a:c62828:pokemon-go
Arknights||a:2f3b45:arknights
Blue Archive||a:2391d6:blue-archive
Azur Lane||a:2e5fa3:azur-lane
Soul Knight||a:5b3a8c:soul-knight
Yu-Gi-Oh!||a:6b1f2a:yu-gi-oh
Gwent||a:4a2020:gwent
Angry Birds||a:c4201d:angry-birds
Plants vs. Zombies||a:4d8b31:plants-vs-zombies
Subway Surfers||a:1f8ec9:subwaysurf
Uno||a:d32f2f:uno
8 Ball Pool||a:14532d:8-ball-pool
Plato||a:4b3bb8:plato
Lichess||a:4a4a4a:lichess
Alan Wake||p:alan-wake
Alien: Isolation|ایلین|p:alien-isolation
Outlast||p:outlast
Amnesia||p:amnesia-the-dark-descent
Life Is Strange||p:life-is-strange
The Stanley Parable||p:the-stanley-parable
Baba Is You||p:baba-is-you
Spec Ops: The Line||p:spec-ops-the-line
Assassin's Creed||a:5a5a5a:assassins-creed
Trackmania||p:trackmania-nations-forever
X-Plane||p:x-plane
Toribash||p:toribash
Teeworlds||p:teeworlds
Xonotic||p:xonotic
Battle for Wesnoth||p:wesnoth
OpenTTD||p:openttd
World of Warcraft||x:8a5a12:WoW
Battlefield||x:d2601a:BF
Escape from Tarkov||x:4a4a3a:EFT
Marvel Rivals||x:d92b2b:MR
Elden Ring||x:8f7430:ER
Helldivers 2||x:3d5a80:HD2
Sea of Thieves||x:0f7f7a:SoT
Dead by Daylight||x:7a1c1c:DBD
Path of Exile||x:6b2f1f:PoE
Baldur's Gate 3||x:7a2b3a:BG3
Monster Hunter||x:2f6b3a:MH
DayZ||x:5a3a2a:DayZ
Arma||x:4b5d2a:AR
Squad (game)||x:4f6b2f:SQD
Hell Let Loose||x:5b5030:HLL
Lethal Company||x:c2471f:LC
R.E.P.O.||x:6a3fb0:REPO
PEAK||x:2f7fc0:PEAK
Palworld||x:1f8fd0:PAL
Lost Ark||x:2c4a7a:LA
StarCraft||x:1c5fb0:SC2
Star Citizen||x:243f6b:SC
Smite||x:b0791a:SMT
Need for Speed||x:c79a00:NFS
Mafia (game)||x:7a1f1f:MAF
'''

APPS_COLOUR = '''
Steam||p:steam
Epic Games||p:epic-games
Riot Games||b:d32936:riot-games
Battle.net||a:148eff:battlenet
Ubisoft||b:2b2b2b:ubisoft
EA||b:ff4747:ea
Rockstar Games||b:d98e00:rockstar-games
PlayStation||b:0070d1:playstation
Xbox||a:107c10:xbox
Nintendo Switch||a:e60012:nintendo-switch-online
Discord||p:discord
Twitch||b:9146ff:twitch
Kick||b:1f9d0a:kick
YouTube||b:ff0000:youtube
Aparat||b:ed145b:aparat
OBS||p:obs
Spotify||p:spotify
SoundCloud||b:ff5500:soundcloud
Apple Music||b:fa2d48:apple-music
Netflix||b:c1070f:netflix
Crunchyroll||b:f47521:crunchyroll
Telegram||p:telegram
WhatsApp||p:whatsapp
Instagram||p:instagram
TikTok||b:111111:tiktok
X||b:111111:x
Reddit||b:ff4500:reddit
Facebook||b:0866ff:facebook
GitHub||b:24292f:github
Patreon||b:111111:patreon
Chrome||p:google-chrome
'''

SIGNS_COLOUR = '''
Music||e:musical-notes
Headphones||e:headphone
Microphone||e:microphone
Studio||e:studio-microphone
Radio||e:radio
Loud||e:speaker-high-volume
Muted||e:muted-speaker
Asleep||e:sleeping-face
Sleep|afk خواب|e:zzz
Bed||e:bed
Hourglass||e:hourglass-not-done
Coffee||e:hot-beverage
Lobby||e:house
Door||e:door
Wave||e:waving-hand
People||e:busts-in-silhouette
Talk||e:speech-balloon
Controller||e:video-game
Joystick||e:joystick
Die||e:game-die
Chess||e:chess-pawn
Cards||e:joker
Swords||e:crossed-swords
Dagger||e:dagger
Bow||e:bow-and-arrow
Shield||e:shield
Bomb||e:bomb
Target||e:bullseye
Skull||e:skull
Pirates|دزد_دریایی|e:skull-and-crossbones
Ghost||e:ghost
Alien||e:alien
Robot||e:robot
Ninja|نینجا|e:ninja
Wizard||e:man-mage
Detective||e:detective
Police||e:police-officer
Dragon||e:dragon-face
Wolf|گرگ|e:wolf
Lion|شیر|e:lion
Fox|روباه|e:fox
Bear|خرس|e:bear
Eagle||e:eagle
Shark||e:shark
Cat||e:cat
Dog||e:dog
Penguin|پنگوئن|e:penguin
Octopus|هشت‌پا|e:octopus
Unicorn||e:unicorn
Crown||e:crown
Star||e:star
Bright star||e:glowing-star
Diamond||e:gem-stone
Trophy||e:trophy
First||e:1st-place-medal
Second|rank رتبه دوم نقره|e:2nd-place-medal
Third|rank رتبه سوم برنز|e:3rd-place-medal
Hundred|صد|e:hundred-points
Muscle||e:flexed-biceps
Fire||e:fire
Lightning||e:high-voltage
Snowflake||e:snowflake
Explosion||e:collision
Rocket||e:rocket
Airplane||e:airplane
Racing car||e:racing-car
Motorcycle||e:motorcycle
Football||e:soccer-ball
Basketball||e:basketball
Checkered flag||e:chequered-flag
Lock||e:locked
Open lock||e:unlocked
Key||e:key
Money||e:money-bag
Gift||e:wrapped-gift
Party||e:party-popper
Cake||e:birthday-cake
Red heart|قلب|e:red-heart
Green heart|قلب|e:green-heart
Blue heart|قلب|e:blue-heart
Purple heart|قلب|e:purple-heart
Flower||e:rose
Blossom||e:cherry-blossom
Clover||e:four-leaf-clover
Sprout||e:seedling
Pizza||e:pizza
Burger||e:hamburger
Popcorn||e:popcorn
Film||e:clapper-board
Television||e:television
Camera||e:camera
Art||e:artist-palette
Theatre||e:performing-arts
Guitar||e:guitar
Piano||e:musical-keyboard
Drum||e:drum
Books||e:books
School||e:graduation-cap
Work||e:briefcase
Laptop||e:laptop
Pencil||e:pencil
Note||e:memo
Pin||e:pushpin
Bell||e:bell
Megaphone||e:megaphone
Information||e:information
Question||e:red-question-mark
Tools||e:hammer-and-wrench
Gear||e:gear
Test||e:test-tube
Idea||e:light-bulb
Search||e:magnifying-glass-tilted-left
Warning||e:warning
Forbidden||e:no-entry
Check||e:check-mark-button
Cross||e:cross-mark
New||e:new-button
Free|رایگان|e:free-button
Versus|vs match مسابقه|e:vs-button
Up||e:top-arrow
Castle||e:castle
Tent||e:tent
Mountain||e:mountain
Volcano||e:volcano
Map||e:world-map
Globe||e:globe-showing-europe-africa
Sun||e:sun
Moon||e:crescent-moon
Red|قرمز|e:red-circle
Orange|نارنجی|e:orange-circle
Yellow|زرد|e:yellow-circle
Green|سبز|e:green-circle
Blue|آبی|e:blue-circle
Purple|بنفش|e:purple-circle
White|سفید|e:white-circle
Black|سیاه|e:black-circle
1||e:keycap-1
2||e:keycap-2
3||e:keycap-3
4||e:keycap-4
5||e:keycap-5
6||e:keycap-6
7||e:keycap-7
8||e:keycap-8
9||e:keycap-9
10||e:keycap-10
'''
# A white sign on a coloured tile: what somebody is on the server, how good they are, letters and levels.
BADGES = '''
Owner|مالک صاحب founder|t:c98a00:crown
Admin|ادمین مدیر administrator|t:d6303a:shield-star
Moderator|مود mod ناظر|t:2f7de0:gavel
Helper|راهنما support پشتیبان|t:0e9a8a:lifebuoy
Developer|dev برنامه‌نویس کدنویس|t:3a4a63:code
VIP|ویژه وی_آی_پی|t:8a3fe0:diamond
Supporter|donator حامی اسپانسر sponsor|t:e0457b:heart
Booster|بوستر|t:e055c8:rocket
Verified|تاییدشده|t:1f9bf0:rosette-discount-check
Veteran|قدیمی old|t:8a5a2b:medal
New member|تازه‌وارد newbie عضو_جدید|t:3f9b46:seedling
Friend|دوست رفیق|t:f07a2a:heart-handshake
Guest user|مهمان مهمون guest|t:6b7480:user
Clan|کلن تیم team|t:7a2fb8:users-group
Leader|لیدر رهبر|t:b3261e:flag
Captain|کاپیتان|t:14507a:anchor
DJ|دی_جی|t:c22fa8:vinyl
Bot|بات ربات|t:4b5bd6:robot
Streamer|استریمر|t:9146ff:broadcast
Content creator|یوتیوبر youtuber|t:e02b2b:movie
Musician|نوازنده خواننده|t:d0568a:music
Designer|طراح دیزاینر|t:e8683c:palette
Teacher|معلم مربی coach|t:2a6f4f:school
Event|ایونت مراسم|t:d99a1c:calendar-event
Winner|برنده قهرمان champion|t:d4a017:trophy
Sniper|تک‌تیرانداز اسنایپر|t:56633a:target
Medic|هیلر healer پزشک|t:d13b3b:first-aid-kit
Tank|تانک|t:3f5873:shield
Fighter|جنگجو دوئلیست duelist|t:a33a2a:swords
Mage|جادوگر|t:5b3fc4:wand
Spy|جاسوس|t:2b2f38:spy
Racer|راننده|t:c7361b:car
Gamer|گیمر|t:2563c9:device-gamepad-2
Night owl|شب‌زنده‌دار|t:28346b:moon
Banned|بن_شده|t:7d1a1a:ban
Muted member|سایلنت|t:7a7f87:volume-off
Bronze|برنز|t:a0632f:award
Silver|نقره|t:8b95a1:award
Gold|طلا گلد|t:cf9a10:award
Platinum|پلاتینیوم|t:2a9d9a:award
Emerald|زمرد|t:0f8f56:award
Diamond rank|الماس دایموند|t:3a7bd9:award
Master|مستر استاد|t:8b35c9:award
Grandmaster|گرندمستر|t:c22a3d:award
Legend|لجند افسانه|t:e06a10:flame
'''
FONT = base64.b64encode((ROOT / 'ui/display.woff2').read_bytes()).decode()
FRAME = '<rect x="1.4" y="1.4" width="25.2" height="25.2" rx="5" fill="none" stroke="#fff" stroke-width="1.6"/>'
SIZE = {1: 17, 2: 13, 3: 10, 4: 8.4, 5: 7.4}  # by the number of letters
# From three letters on they are drawn as wide as the frame allows.
def lines(t, words=''):
    """`words`: a list whose words count for the icons of the same name here."""
    had = {n: w for n, w, _ in lines(words)} if words else {}
    return [(n, w or had.get(n, ''), s) for n, w, s in (l.split('|') for l in t.strip().splitlines())]
HUES = 'e03e3e e0672a d99a1c 7fa31a 3f9b46 0e9a8a 1f8fd0 2f62e0 6a4be0 a03fd8 d63fa8 d9446e'.split()
def tiles():
    """Levels and letters, each beside the next in another colour."""
    return [(f'Level {n}', f'lvl_{n} لول_{n} سطح_{n}', f'x:{HUES[(n - 1) // 5 % 12]}:{n}') for n in range(1, 61)] + [(f'Letter {c}', '', f'x:{HUES[i % 12]}:{c}') for i, c in enumerate('ABCDEFGHIJKLMNOPQRSTUVWXYZ')]

# Emoji by the groups of Unicode. Left out: the same thing in several skins and genders, and what nobody should wear on a server.
EMOJI = {'faces': ('Smileys & Emotion', 'People & Body'), 'nature': ('Animals & Nature',), 'food': ('Food & Drink',), 'play': ('Activities',), 'places': ('Travel & Places',), 'things': ('Objects',), 'symbols': ('Symbols',)}
NOT = re.compile(r'^(man|woman|men|women|person|people|kiss|couple|family)-|-(tone|skin)|middle-finger|cigarette|pregnant|breast-feeding|pile-of-poo|people-holding|no-one-under|-family|^japanese-.*-button|bikini|briefs|one-piece-swimsuit|^(trade-mark|registered|copyright|face-in-clouds|distorted-face)$')
def bilingual(tree, c):
    t = tree.get(c) or tree.get(c.replace('\ufe0f', '')) or {}; return [w for w in t.get('tts', []) + t.get('default', [])]
def emoji(d, sets, groups):
    by, names = {g['name']: g['emojis'] for g in json.loads((d / 'emoji.json').read_text())}, {k: json.loads((d / f'words-{k}.json').read_text())['annotations']['annotations'] for k in ('fa', 'en')}; out = []
    for g in groups:
        for e in by[g]:
            key = e['slug'].replace('_', '-'); f = sets['e']
            if NOT.search(key) or key not in f['icons'] and key not in f.get('aliases', {}): continue
            words = []
            for w in bilingual(names['fa'], e['emoji']) + bilingual(names['en'], e['emoji']):
                w = re.sub(r'[|\s]+', '_', w.strip())
                if w not in words and len(' '.join(words + [w])) < 190: words.append(w)
            out.append((e['name'][:1].upper() + e['name'][1:], ' '.join(words), 'e:' + key))
    return out
# What people call a country, beside its official names.
CALLED = {'us': 'usa america آمریکا امریکا', 'gb': 'britain great_britain england انگلیس', 'tr': 'turkey', 'ae': 'uae emirates', 'nl': 'holland', 'cz': 'czech_republic', 'ci': 'ivory_coast', 'kr': 'korea کره', 'ru': 'روس'}
def flags(d, sets):
    en, fa = (json.loads((d / f'lands-{k}.json').read_text())['main'][k]['localeDisplayNames']['territories'] for k in ('en', 'fa'))
    l = [(en.get(c + '-alt-short') or n, f'{c.lower()} {n.replace(" ", "_")} {CALLED.get(c.lower(), "")} ' + ' '.join(fa[x].replace(' ', '_') for x in (c, c + '-alt-short', c + '-alt-variant') if x in fa), 'c:' + c.lower()) for c, n in en.items() if re.fullmatch('[A-Z]{2}', c) and c.lower() in sets['c']['icons'] and c not in ('ZZ', 'XA', 'XB', 'EZ', 'QO')]
    l += [('England', 'انگلیس انگلستان', 'c:gb-eng'), ('Scotland', 'اسکاتلند', 'c:gb-sct'), ('Wales', 'ولز', 'c:gb-wls')]
    return sorted(l, key=lambda x: (x[2] != 'c:ir', x[0]))

# What the window shows, in this order. The app reads this list from the web too (`index.json`), so a new pack needs no update. `names`: the names
# of channels are compared with these packs. `ink`: shapes in the colour of the theme.
SETS = [
    {'id': 'mono', 'fa': 'یک‌رنگ', 'en': 'One colour', 'ink': True, 'packs': [('games', 'بازی‌ها', 'Games', 1), ('signs', 'نشانه‌ها', 'Signs', 1), ('apps', 'برنامه‌ها', 'Apps', 1)]},
    {'id': 'colour', 'fa': 'رنگی', 'en': 'Colourful', 'packs': [('games-colour', 'بازی‌ها', 'Games', 1), ('signs-colour', 'نشانه‌ها', 'Signs', 1), ('apps-colour', 'برنامه‌ها', 'Apps', 1), ('badges', 'نقش و رنک', 'Roles and ranks', 0), ('flags', 'پرچم‌ها', 'Flags', 0)]},
    {'id': 'emoji', 'fa': 'ایموجی', 'en': 'Emoji', 'packs': [('faces', 'آدم‌ها', 'People', 0), ('nature', 'طبیعت', 'Nature', 0), ('food', 'خوراکی', 'Food', 0), ('play', 'سرگرمی', 'Fun', 0), ('places', 'جاها', 'Places', 0), ('things', 'وسیله‌ها', 'Things', 0), ('symbols', 'نمادها', 'Symbols', 0)]}]
INK = {p[0] for s in SETS if s.get('ink') for p in s['packs']}
def packs(d, sets):
    return {'games': lines(GAMES), 'signs': lines(SIGNS), 'apps': lines(APPS), 'games-colour': lines(GAMES_COLOUR, GAMES), 'signs-colour': lines(SIGNS_COLOUR, SIGNS), 'apps-colour': lines(APPS_COLOUR, APPS),
            'badges': lines(BADGES) + tiles(), 'flags': flags(d, sets), **{k: emoji(d, sets, g) for k, g in EMOJI.items()}}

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
    def npm(pack, path, to):
        if to.exists(): return
        info = json.load(urllib.request.urlopen(f'https://registry.npmjs.org/{pack}/latest'))
        with tarfile.open(fileobj=io.BytesIO(urllib.request.urlopen(info['dist']['tarball']).read())) as z: to.write_bytes(z.extractfile('package/' + path).read())
    for p in NPM.values(): npm('@iconify-json/' + p, 'icons.json', d / (p + '.json'))
    for to, (pack, path) in DATA.items(): npm(pack, path, d / to)

def drawing(d, sets, src):
    """One icon as a picture for the page, how large it stands in its cell, and the colour of its tile if it has one."""
    k, _, name = src.partition(':'); tile = re.match('([0-9a-f]{6}):', name); tile = '#' + tile[1] if tile else ''; name = name[7:] if tile else name
    if k == 'x':
        size = SIZE[len(name)]
        # The letters are as wide as the frame allows, in the font of the headings.
        return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28" width="224" height="224"><style>@font-face{{font-family:D;src:url(data:font/woff2;base64,{FONT});font-weight:200 900}}</style>{"" if tile else FRAME}<text x="14" y="{14 + size * .355}" text-anchor="middle" font-family="D" font-weight="700" font-size="{size}" fill="#fff"{' textLength="19.5" lengthAdjust="spacingAndGlyphs"' if len(name) > 2 else ""}>{name}</text></svg>', 32 if tile else 28, tile
    if k == 'p':
        t = (d / 'papirus' / (name + '.svg')).read_text()
        while t.startswith('-> '): t = (d / 'papirus' / t[3:]).read_text()
        return t, 0, ''
    s = sets[k]; i = s['icons'].get(name) or s['icons'][s['aliases'][name]['parent']]; body = i['body']
    # Lines are equally thick, whatever they were drawn on.
    if k == 'a': body = f'<g stroke-width="2.7">{re.sub(r'stroke-width="[^"]*"', '', body)}</g>'
    w, h = i.get('width', s.get('width', 16)), i.get('height', s.get('height', 16))
    return f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="{i.get("left", 0)} {i.get("top", 0)} {w} {h}" width="{w * 8}" height="{h * 8}">{body.replace("currentColor", "#fff")}</svg>', {'a': 28, 'b': 20 if tile else 22, 't': 25 if tile else 28, 'l': 28, 'e': 30, 'c': 28}[k], tile or ('#0000' if k == 'c' else '')

# Draws the cells. A coloured picture is measured first: the colour just inside its edge is the background, and how far a point is from it says how
# much of the shape is there.
DRAW = '''async ([l, cols, ink]) => {
  const c = document.createElement('canvas'); c.width = cols * 32; c.height = Math.ceil(l.length / cols) * 32; const x = c.getContext('2d'); x.imageSmoothingQuality = 'high';
  for (const [n, [u, side, back]] of l.entries()) {
    const i = new Image(); i.src = u; await i.decode(); const X = n % cols * 32, Y = Math.floor(n / cols) * 32;
    if (back) { x.fillStyle = back; x.beginPath(); x.roundRect(X, Y, 32, 32, 7); x.fill(); }
    if (!ink && !back) {
      // In its own colours. What is mostly dark gets a thin light edge, or it could not be seen in a dark list.
      const o = document.createElement('canvas'), k0 = side || 30; o.width = o.height = 32; const q = o.getContext('2d', { willReadFrequently: true }); q.imageSmoothingQuality = 'high'; const put = s => { const k = Math.min(s / i.width, s / i.height), w = i.width * k, h = i.height * k; q.clearRect(0, 0, 32, 32); q.drawImage(i, (32 - w) / 2, (32 - h) / 2, w, h); }; put(k0);
      const p = q.getImageData(0, 0, 32, 32).data; let all = 0, low = 0; for (let k = 0; k < p.length; k += 4) if (p[k + 3] > 128) { all++; if (p[k] * .3 + p[k + 1] * .59 + p[k + 2] * .11 < 70) low++; }
      if (low / all > .4) { put(28); const e = document.createElement('canvas'); e.width = e.height = 32; const y = e.getContext('2d'); for (let a = 0; a < 16; a++) y.drawImage(o, Math.cos(a * Math.PI / 8) * 1.3, Math.sin(a * Math.PI / 8) * 1.3); y.globalCompositeOperation = 'source-in'; y.fillStyle = '#e9edf0'; y.fillRect(0, 0, 32, 32); x.drawImage(e, X, Y); }
      x.drawImage(o, X, Y); continue;
    }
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
        for name, l in packs(d, sets).items():
            assert len({n for n, *_ in l}) == len(l), 'a name twice'; cells = []
            for n, _, src in l: t, *how = drawing(d, sets, src); cells.append(['data:image/svg+xml;base64,' + base64.b64encode(t.encode()).decode(), *how])
            out[name] = {'cols': COLS, 'icons': [[n, w] for n, w, _ in l], 'sheet': await g.evaluate(DRAW, [cells, COLS, name in INK])}
            (ROOT / 'packs').mkdir(exist_ok=True); (ROOT / 'packs' / (name + '.json')).write_text(json.dumps(out[name], ensure_ascii=False, separators=(',', ':')) + '\n'); print(name, len(l), len(out[name]['sheet']))
        (ROOT / 'packs/index.json').write_text(json.dumps({'sets': [{**s, 'packs': [{'id': i, 'fa': f, 'en': e, **({'names': True} if n else {})} for i, f, e, n in s['packs']]} for s in SETS]}, ensure_ascii=False, indent=1) + '\n')
        if look:
            await g.set_viewport_size({'width': COLS * 64, 'height': 900}); await g.set_content('<body style="margin:0;background:#070a09">' + ''.join(f'<img style="display:block;width:{COLS * 64}px;margin-bottom:20px" src="data:image/png;base64,{v["sheet"]}">' for v in out.values())); await g.screenshot(path=look, full_page=True)
        await b.close()
if __name__ == '__main__': asyncio.run(main(Path(sys.argv[1]), sys.argv[2] if len(sys.argv) > 2 else ''))
