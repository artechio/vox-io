'use strict';
/* Sounds that stand in the group Built-in from the start, before our own clips: links to myinstants.com, chosen by hand, short and well known.
   Nothing of them comes with the app: a clip is fetched from the site when the group is opened or it is pressed, and then stays.
   Are they still there? `cargo run --release -p voxio-core --example links_eval -- <folder>`. The first six also stand beside the call.
   The third word is the group they were in with 0.19 and 0.20 (`was`), only needed to bring them from there. */
const SITE = [
  ['vine-boom', 'Vine boom', 'meme'],
  ['movie_1', 'Bruh', 'meme'],
  ['airhorn_1', 'Airhorn', 'alarm'],
  ['ba-dum-tss_zeVX10M', 'Ba dum tss', 'fun'],
  ['emotional-damage-meme', 'Emotional damage', 'lose'],
  ['gta-san-andreas-mission-complete-sound-hq', 'Mission passed', 'win'],

  ['ta-da_yFmzUlv', 'Ta-da', 'win'],
  ['anime-wow-sound-effect', 'Anime wow', 'win'],
  ['final-fantasy-vii-victory-fanfare-1', 'Victory fanfare', 'win'],
  ['lets-go-meme_m93gdas', 'Let’s go', 'win'],
  ['another-one_dPvHt2Z', 'Another one', 'win'],
  ['-click-nice', 'Nice', 'win'],
  ['hallelujahshort.swf', 'Hallelujah', 'win'],
  ['crowd-cheering-applause', 'Crowd cheering', 'win'],
  ['ok-lets-goo', 'OK, let’s go', 'win'],

  ['spongebob-fail', 'SpongeBob fail', 'lose'],
  ['the-price-is-right-losing-horn_1', 'Losing horn', 'lose'],
  ['mission-failed-well-get-em-next-time-sound-effect-zxhixnbk', 'Mission failed', 'lose'],
  ['dark-souls-you-died-sound-effect_hm5sYFG', 'You died', 'lose'],
  ['gta-v-death-sound-effect-102', 'Wasted', 'lose'],
  ['boo-womp-spongebob', 'Boo-womp', 'lose'],
  ['epic-fail-trumpet', 'Fail trumpet', 'lose'],
  ['directed-by-robert-b_voI2Z4T', 'Directed by…', 'lose'],
  ['to-be-continued-meme', 'To be continued', 'lose'],

  ['awkward-cricket-sound-effect', 'Crickets', 'fun'],
  ['sitcom-laughing-1', 'Sitcom laugh', 'fun'],
  ['spongebob-laughing-sound-effect', 'SpongeBob laugh', 'fun'],
  ['minion_laughing', 'Minion laugh', 'fun'],
  ['dog-laughing-hihihi', 'Dog laugh', 'fun'],
  ['cartoon-boing_7vRWDlc', 'Boing', 'fun'],
  ['clown-horn-short', 'Clown horn', 'fun'],
  ['mac-quack', 'Quack', 'fun'],
  ['slap-sound-effect-funny-memes', 'Slap', 'fun'],

  ['engineer_no01_1', 'Nope', 'meme'],
  ['run-vine-sound-effect', 'Run!', 'meme'],
  ['nani_aIc0958', 'Nani?', 'meme'],
  ['yt1s_wU4BGgD', 'What da dog doin', 'meme'],
  ['why-are', 'Why are you running?', 'meme'],
  ['heknew', 'At this moment he knew', 'meme'],
  ['metal-pipe-clang', 'Metal pipe', 'meme'],
  ['rick-roll_B9ZrDk1', 'Rickroll', 'meme'],
  ['obi-wan-hello-there', 'Hello there', 'meme'],

  ['curb-your-enthusiasm', 'Curb your enthusiasm', 'mood'],
  ['a-few-moments-later-hd', 'A few moments later', 'mood'],
  ['meme-violin-sad-violin', 'Sad violin', 'mood'],
  ['sudden-suspense-sound-effect', 'Dun dun!', 'mood'],
  ['x-files-theme-short-version', 'The X-Files', 'mood'],
  ['dundundun', 'Jaws', 'mood'],
  ['titanic-flute_d0nkKls', 'Titanic flute', 'mood'],
  ['musica-elevador-short', 'Elevator music', 'mood'],
  ['romantico-careless-whisper', 'Careless whisper', 'mood'],
  ['vicetone-tony-igy-astronomia-2014-audiotrimmer', 'Coffin dance', 'mood'],

  ['tindeck_1', 'Metal Gear alert', 'alarm'],
  ['au-button', 'Emergency meeting', 'alarm'],
  ['fbi-open-the-door', 'FBI, open the door', 'alarm'],
  ['door-knock-sound_TBbtlYE', 'Knock knock', 'alarm'],
  ['school-bell-ringing-sound-effect', 'School bell', 'alarm'],
  ['ringing_phone-mike_koenig-1503628110', 'Old phone', 'alarm'],
  ['windows-xp-critical-error-full-version', 'Windows XP error', 'alarm'],
  ['school-intercom-tone', 'Intercom', 'alarm'],

  ['mario_coin_sound', 'Mario coin', 'game'],
  ['roblox-death-sound_1', 'Oof', 'game'],
  ['levelup', 'Minecraft level up', 'game'],
  ['pubg-pan-sound-effect', 'PUBG pan', 'game'],
  ['cs-go-headshot-sound', 'Headshot', 'game'],
  ['bomb-has-been-planted-sound-effect-csgo', 'Bomb has been planted', 'game'],
  ['counter-terrorist-win', 'CTs win', 'game'],
  ['announcer_1stblood_01', 'First blood', 'game'],
  ['20_2', 'Finish him!', 'game'],
  ['hadouken-sound-effect-256-kbps', 'Hadoken', 'game'],
  ['8d82b5_pacman_dies_sound_effect', 'Pac-Man dies', 'game'],
  ['among-us-role-reveal-sound', 'Among Us reveal', 'game'],
].map(([f, name, was]) => ({ id: 's:' + f, name, was, kind: 'own', path: '', src: `https://www.myinstants.com/media/sounds/${f}.mp3`, volume: .8 }));
const LINKS = Object.fromEntries(SITE.map(p => [p.id, p.was])); for (const p of SITE) delete p.was;
/* Their shapes, so that a pad can show its own before the clip is here: how loud it is from left to right (`shape` in core/src/even.rs). */
const SHAPES = Object.fromEntries(`:applause 58999999987653 :boing 98765443322211 :boo 37899989877541 :boom 97654322211110 :buzzer 88889797988979 :choir 37999989988643 :clock 99990089998000 :coin 88976544332211 :combo 88888898765443 :count 80080075069972 :crickets 79655984589500 :ding 98765544333222 :dream 89999999754321 :drum 33444455559732 :duel 87889996899982 :elevator 98979898885321 :fall 99999999995942 :fanfare 65879799999998 :gameover 88778586998753 :heart 98309761788200 :honk 99705888886000 :horn 87786999999996 :laser 99888776655432 :levelup 88889865443222 :phone 99999628999973 :powerdown 89889989966653 :quack 99850199886000 :raspberry 89999999889885 :reload 70008300769000 :rimshot 98844765432221 :run 98888878777763 :sad 99898989999998 :scratch 85873889998641 :shot 96432221111100 :siren 99999999999998 :slide 99999779999997 :sting 87879988888886 :suspense 35567778899985 :teleport 47889899997532 :thud 97875433221100 :violin 67677988889998 :whistle 97699999999981 -click-nice 52653226985432 20_2 77879654442211 8d82b5_pacman_dies_sound_effect 99999989898882 a-few-moments-later-hd 28789687675765 airhorn_1 99888888888883 among-us-role-reveal-sound 34698655433210 anime-wow-sound-effect 89886644332210 announcer_1stblood_01 99754787543210 another-one_dPvHt2Z 78998867755431 au-button 67789889888878 awkward-cricket-sound-effect 87685885886984 ba-dum-tss_zeVX10M 95876544200000 bomb-has-been-planted-sound-effect-csgo 69858473564332 boo-womp-spongebob 47975689310000 cartoon-boing_7vRWDlc 89877655443321 clown-horn-short 79768688779720 counter-terrorist-win 68988658732100 crowd-cheering-applause 79999999998764 cs-go-headshot-sound 99663221100000 curb-your-enthusiasm 88888887888889 dark-souls-you-died-sound-effect_hm5sYFG 47889998753221 directed-by-robert-b_voI2Z4T 78998888889889 dog-laughing-hihihi 87656875477479 door-knock-sound_TBbtlYE 85767953211111 dundundun 87898998878888 emotional-damage-meme 23727897887886 engineer_no01_1 35578977321211 epic-fail-trumpet 98686749987410 fbi-open-the-door 76676999988898 final-fantasy-vii-victory-fanfare-1 68989967676676 gta-san-andreas-mission-complete-sound-hq 98989858896321 gta-v-death-sound-effect-102 78889876433320 hadouken-sound-effect-256-kbps 37689999874785 hallelujahshort.swf 68999987888520 heknew 88795761126882 lets-go-meme_m93gdas 69863887532222 levelup 58978974332211 mac-quack 98500000000000 mario_coin_sound 98776542000000 meme-violin-sad-violin 76967799887642 metal-pipe-clang 99999999999998 minion_laughing 74759977678879 mission-failed-well-get-em-next-time-sound-effect-zxhixnbk 68899788999877 movie_1 35998885210000 musica-elevador-short 78987778888887 nani_aIc0958 59998888888631 obi-wan-hello-there 33357985854343 ok-lets-goo 32898878732333 pubg-pan-sound-effect 26976543200000 rick-roll_B9ZrDk1 77898999899988 ringing_phone-mike_koenig-1503628110 99999940000000 roblox-death-sound_1 37987664200000 romantico-careless-whisper 79888889887899 run-vine-sound-effect 64899999999998 school-bell-ringing-sound-effect 98999999898974 school-intercom-tone 88898976544442 sitcom-laughing-1 69997443222100 slap-sound-effect-funny-memes 29852000000000 spongebob-fail 99876666655544 spongebob-laughing-sound-effect 98888788998893 sudden-suspense-sound-effect 36999654432221 ta-da_yFmzUlv 88987777620000 the-price-is-right-losing-horn_1 98978888876420 tindeck_1 79975544432100 titanic-flute_d0nkKls 88878868889999 to-be-continued-meme 75577889899998 vicetone-tony-igy-astronomia-2014-audiotrimmer 35776799999864 vine-boom 88898999887765 why-are 99799897887588 windows-xp-critical-error-full-version 89987654332210 x-files-theme-short-version 98765546887776 yt1s_wU4BGgD 36457796664332`.split(' ').flatMap((k, i, l) => i % 2 ? [] : [[k, l[i + 1]]]));
