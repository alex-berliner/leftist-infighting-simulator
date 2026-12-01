//! The story: codec calls, rival confrontations, twists and the ending.
//!
//! Beats are keyed by sector (0-3) so they work whichever rival cells a run draws.
use alloc::{borrow::Cow, format, string::String, vec, vec::Vec};

use super::*;

pub const P_KLEYA: u8 = 11;

/// Save-file facts Dedra reads back to you in the finale.
#[derive(Clone, Copy, Default)]
pub struct Dossier {
    pub runs: u32,
    pub stitches: u32,
    pub kills: u32,
    pub minutes: u32,
    pub cells: u32,
    pub initials: [u8; 3],
}

impl Dossier {
    pub fn from_save(s: &SaveData) -> Self {
        Dossier {
            runs: s.stats.runs + 1,
            stitches: s.stats.stitches,
            kills: s.stats.kills,
            minutes: s.stats.frames / 3600,
            cells: (s.cells_played & 0x1ff).count_ones(),
            initials: s.last_initials,
        }
    }
}

/// Codec frequency shown for whoever is on the left-hand side of the call.
pub fn frequency(portrait: u8) -> &'static str {
    match portrait {
        P_KLEYA => "140.85",
        P_LUTHEN => "141.12",
        P_SYRIL => "140.48",
        P_DEDRA => "148.41",
        _ => "141.80",
    }
}

fn first_name(full: &str) -> &str {
    full.split(' ').next().unwrap_or(full)
}

/// "SAW" -> "SAAAAW", "KINO" -> "KINOOOO": the last vowel, stretched.
fn stretched(name: &str) -> String {
    let b = name.as_bytes();
    let mut out = String::new();
    let last = b.iter().rposition(|c| b"AEIOU".contains(c));
    for (i, &c) in b.iter().enumerate() {
        out.push(c as char);
        if Some(i) == last {
            for _ in 0..3 {
                out.push(c as char);
            }
        }
    }
    out
}

impl Game {
    fn text(t: impl Into<Cow<'static, str>>) -> Cow<'static, str> {
        t.into()
    }

    /// A line spoken by you (your cell's leader, or your own cell).
    pub fn me(&self, t: impl Into<Cow<'static, str>>, codec: bool) -> Line {
        let c = &CELLS[self.cfg.cell];
        let name = if self.cfg.cell == CUSTOM_CELL { name14(&self.custom_name) } else { name14(c.leader.as_bytes()) };
        Line { portrait: c.portrait, name, text: Self::text(t), codec, right: true }
    }

    fn npc(portrait: u8, name: &str, t: impl Into<Cow<'static, str>>, codec: bool) -> Line {
        Line { portrait, name: name14(name.as_bytes()), text: Self::text(t), codec, right: false }
    }

    fn kleya(t: impl Into<Cow<'static, str>>) -> Line {
        Self::npc(P_KLEYA, "KLEYA", t, true)
    }

    fn luthen(t: impl Into<Cow<'static, str>>) -> Line {
        Self::npc(P_LUTHEN, "AXIS", t, true)
    }

    fn syril(t: impl Into<Cow<'static, str>>) -> Line {
        Self::npc(P_SYRIL, "SYRIL KARN", t, true)
    }

    fn dedra(t: impl Into<Cow<'static, str>>, codec: bool) -> Line {
        Self::npc(P_DEDRA, "DEDRA MEERO", t, codec)
    }

    fn rival_says(&self, k: u32, t: impl Into<Cow<'static, str>>) -> Line {
        match self.sector_rival(k) {
            Some(c) => Self::npc(CELLS[c].portrait, CELLS[c].leader, t, false),
            None => Self::dedra(t, false),
        }
    }

    /// Short name used when someone shouts for you.
    fn my_call_sign(&self) -> String {
        if self.cfg.cell == CUSTOM_CELL {
            let n = core::str::from_utf8(&self.custom_name).unwrap_or("").trim();
            String::from(first_name(n))
        } else {
            String::from(first_name(CELLS[self.cfg.cell].leader))
        }
    }

    fn target_brief(&self, k: u32, lead: &str) -> Cow<'static, str> {
        match self.sector_rival(k) {
            Some(c) => Cow::Owned(format!("{lead}{}, OUT OF {}. THEIR LEADER IS {}.", CELLS[c].name, CELLS[c].home, CELLS[c].leader)),
            None => Cow::Borrowed("THE ISB."),
        }
    }

    fn taunt_and_retort(&self, k: u32) -> Vec<Line> {
        match self.sector_rival(k) {
            Some(c) => {
                let mine = &CELLS[self.cfg.cell];
                let retort = if k % 2 == 0 { mine.retort } else { mine.retort2 };
                vec![Self::npc(CELLS[c].portrait, CELLS[c].leader, CELLS[c].taunt, false), self.me(retort, false)]
            }
            None => Vec::new(),
        }
    }

    /// Story for the start of the current wave (sector openers and mid-sector calls).
    pub fn wave_story(&self) -> Vec<Line> {
        let k = self.wave_sector_k();
        match (self.wave - 1) % 5 {
            0 => self.sector_intro(k),
            2 if k < 4 && !self.is_daily_quiet() => self.mid_call(k),
            _ => Vec::new(),
        }
    }

    fn is_daily_quiet(&self) -> bool {
        false
    }

    fn sector_intro(&self, k: u32) -> Vec<Line> {
        let mut v = Vec::new();
        match k {
            0 => {
                v.push(Self::kleya("THIS IS KLEYA ON 140.85. DO YOU READ ME?"));
                v.push(self.me("LOUD AND CLEAR. WHERE'S AXIS?", true));
                v.push(Self::kleya("AXIS DOESN'T SPEAK TO CELLS. HE BARELY SPEAKS TO ME. I SPEAK FOR HIM."));
                v.push(Self::kleya("HERE'S THE SITUATION. THE EMPIRE IS TIGHTENING ITS GRIP. AND THE REBELLION IS... BUSY."));
                v.push(self.me("BUSY DOING WHAT?", true));
                v.push(Self::kleya("FIGHTING ITSELF. EIGHT CELLS, EIGHT IDEOLOGIES, ZERO COORDINATION."));
                v.push(Self::kleya("THEY SPEND MORE AMMUNITION ON EACH OTHER THAN ON THE EMPIRE. THE EMPIRE HAS NOTICED."));
                v.push(Self::kleya("AXIS WANTS ONE REBELLION. YOUR MISSION: BRING THE OTHER CELLS INTO LINE."));
                v.push(self.me("AND IF THEY DON'T WANT TO COME?", true));
                v.push(Self::kleya("THEN YOU STITCH THEM IN. DASH A LOOP AROUND THEM AND THEY'RE PART OF THE COALITION."));
                v.push(Self::kleya("WHETHER THEY LIKE IT OR NOT."));
                v.push(self.me("SOLIDARITY AT NEEDLEPOINT.", true));
                v.push(Self::kleya("AXIS PREFERS 'ENTHUSIASTIC CONSENSUS'."));
                let c = &CELLS[self.cfg.cell];
                v.push(self.me(c.intro[0], true));
                v.push(self.me(c.intro[1], true));
                v.push(Self::kleya(self.target_brief(0, "FIRST TARGET: ")));
            }
            1 => {
                v.push(Self::kleya("THAT'S ONE MORE CELL IN THE COALITION. AXIS SAID 'ACCEPTABLE'. FROM HIM, THAT'S A PARADE."));
                v.push(self.me("KLEYA. THEY CAME FOR US BECAUSE SOMEONE TOLD THEM WE WERE ISB.", true));
                v.push(Self::kleya("CELLS SAY A LOT OF THINGS RIGHT AFTER THEY'VE BEEN STITCHED."));
                v.push(self.me("YOU DIDN'T ANSWER THE QUESTION.", true));
                v.push(Self::kleya(self.target_brief(1, "NEXT TARGET: ")));
                v.push(Self::kleya("THEY'VE BEEN EXPECTING YOU. THAT SHOULD WORRY YOU MORE THAN IT DOES."));
            }
            2 => {
                if self.cfg.cell == 1 {
                    // you are Luthen: the twist lands on Kleya instead
                    v.push(Self::kleya("YOU'VE BEEN ASKING WHO SENT THE TIPS."));
                    v.push(self.me("THEY CARRY MY CODE. I DIDN'T SEND THEM.", true));
                    v.push(Self::kleya("NO. I DID. IN YOUR NAME."));
                    v.push(self.me("...WHY?", true));
                    v.push(Self::kleya("BECAUSE YOU WOULD HAVE, EVENTUALLY. I SAVED YOU THE GUILT. THAT'S MY SACRIFICE."));
                    v.push(self.me("KLEYA. THAT IS EXACTLY WHAT I WOULD HAVE DONE.", true));
                    v.push(Self::kleya("I KNOW. I LEARNED FROM THE BEST."));
                } else {
                    v.push(Self::luthen("KLEYA TELLS ME YOU'VE BEEN ASKING QUESTIONS."));
                    v.push(self.me("THE TIPS CARRIED YOUR CODE, AXIS. YOU TURNED THE CELLS ON EACH OTHER.", true));
                    v.push(Self::luthen("I TURNED THEM ON WEAKNESS. A CELL THAT CAN'T SURVIVE YOU WON'T SURVIVE THE EMPIRE."));
                    v.push(Self::luthen("EVERY TIP EITHER MADE A CELL STRONGER OR MADE IT PART OF YOURS."));
                    v.push(Self::luthen("THE REBELLION IS GROWING A SPINE. YOU'RE THE SPINE."));
                    v.push(self.me("PEOPLE GOT HURT.", true));
                    v.push(Self::luthen("PEOPLE ALWAYS GET HURT. I JUST DECIDE WHICH ONES, AND WHEN, AND FOR WHAT."));
                    v.push(Self::luthen("I USE THE EMPIRE'S OWN TOOLS. LIES. FEAR. DIVISION."));
                    v.push(Self::luthen("I BURN MY DECENCY SO THAT SOMEONE ELSE GETS A FUTURE. THAT IS MY SACRIFICE."));
                    v.push(Self::luthen("SO FINISH THE JOB. UNITE THEM. THEN HATE ME, IF IT HELPS. IT USUALLY DOES."));
                    v.push(Self::kleya("...I'M SORRY. I WANTED TO TELL YOU."));
                }
                v.push(Self::kleya(self.target_brief(2, "LAST CELL: ")));
            }
            3 => {
                v.push(Self::syril("HELLO. THIS IS SYRIL KARN. I'M SORRY. I'VE BEEN ON THIS FREQUENCY THE WHOLE TIME."));
                v.push(Self::syril("EVERY CALL. EVERY TIP. EVERY ARGUMENT."));
                v.push(Self::syril("I TRANSCRIBED IT ALL FOR SUPERVISOR MEERO. IN TRIPLICATE. WITH TABS."));
                v.push(Self::kleya("WE'RE COMPROMISED. ALL OF US. FROM THE START."));
                v.push(Self::dedra("THANK YOU, SYRIL. THAT WILL DO.", true));
                v.extend(self.dossier_lines());
                v.push(Self::dedra("OPERATION FRACTURE NEVER NEEDED TO DEFEAT THE REBELLION.", true));
                v.push(Self::dedra("WE ONLY HAD TO WAIT WHILE IT AUDITED ITSELF TO DEATH.", true));
                v.push(Self::dedra("AXIS LIT THE FUSES. WE MADE SURE THEY ARRIVED. YOU DID THE REST. THE EMPIRE IS GRATEFUL.", true));
                v.push(self.me("THEN YOU MADE ONE MISTAKE.", true));
                v.push(Self::dedra("AND WHAT WAS THAT?", true));
                v.push(self.me("YOU GAVE EVERY CELL THE SAME ENEMY.", true));
                v.push(Self::dedra("...SYRIL. CANCEL MY AFTERNOON.", true));
            }
            _ => {
                if self.sector_rival(k).is_none() {
                    v.push(Self::dedra("YOU AGAIN. WE'VE OPENED A NEW FILE. IT'S CALLED 'FRACTURE II'.", true));
                    v.push(self.me("BRING THE WALL.", true));
                } else {
                    let c = self.sector_rival(k).unwrap();
                    v.push(Self::kleya(Cow::Owned(format!("BAD NEWS. {} SPLIT FROM THE COALITION. AGAIN. THEY CALL IT A 'PRINCIPLED DEPARTURE'.", CELLS[c].name))));
                }
            }
        }
        v.extend(self.taunt_and_retort(k));
        v
    }

    /// Dedra reads your save file back to you.
    fn dossier_lines(&self) -> Vec<Line> {
        let d = self.dossier;
        let me = self.my_call_sign();
        let mut v = Vec::new();
        v.push(Self::dedra(Cow::Owned(format!("HELLO, {me}. WE'VE NEVER MET. I KNOW EVERYTHING ABOUT YOU.")), true));
        if d.runs <= 1 {
            v.push(Self::dedra("THIS IS YOUR FIRST RUN. HOW SWEET. THE EMPIRE LOVES AN IDEALIST.", true));
        } else {
            v.push(Self::dedra(Cow::Owned(format!("YOU'VE STARTED {} RUNS. YOU KEEP COMING BACK. SO DO WE.", d.runs)), true));
        }
        v.push(Self::dedra(Cow::Owned(format!("YOU'VE STITCHED {} LOOPS AND TAKEN DOWN {} RIVALS. NOT ONE OF THEM WAS IMPERIAL.", d.stitches, d.kills)), true));
        if d.cells <= 1 {
            v.push(Self::dedra("AND ALWAYS THE SAME CELL. HOW... DOGMATIC.", true));
        } else {
            v.push(Self::dedra(Cow::Owned(format!("YOU'VE BELONGED TO {} DIFFERENT CELLS. YOU SPLIT MORE OFTEN THAN THEY DO.", d.cells)), true));
        }
        if &d.initials != b"AAA" {
            let ini = core::str::from_utf8(&d.initials).unwrap_or("???");
            v.push(Self::dedra(Cow::Owned(format!("YOUR INITIALS ARE {ini}. I HAVE A FILE. IT HAS A WALL. SYRIL MADE THE WALL.")), true));
        } else if d.minutes > 0 {
            v.push(Self::dedra(Cow::Owned(format!("{} MINUTES SPENT FIGHTING OTHER REBELS. THE EMPIRE COULDN'T HAVE PLANNED IT BETTER. WE TRIED.", d.minutes)), true));
        }
        v.push(Self::dedra("NOW. PUT YOUR THUMB ON THE A BUTTON. I CAN TELL WHEN YOU'RE ABOUT TO DASH. YOU TENSE UP.", true));
        v
    }

    fn mid_call(&self, k: u32) -> Vec<Line> {
        match k {
            0 => vec![
                Self::kleya("KLEYA HERE. A REMINDER FROM AXIS: BRIGHT THREAD BURNS ANYONE WHO TOUCHES IT."),
                Self::kleya("HE SAYS IT'S A METAPHOR."),
                self.me("FOR WHAT?", true),
                Self::kleya("HE DIDN'T SAY. HE NEVER SAYS. THAT'S HOW YOU KNOW IT'S IMPORTANT."),
            ],
            1 => vec![
                Self::syril("THIS IS SYRIL KARN. I'M NOT SUPPOSED TO BE ON THIS FREQUENCY."),
                Self::syril("I HAVE A WALL. YOUR CELL IS ON IT. THERE IS STRING. THE STRING IS RED."),
                Self::syril("I JUST WANTED YOU TO KNOW THAT I UNDERSTAND YOU. NOBODY ELSE DOES. NOBODY ELSE TRIES."),
                self.me("...KLEYA, WHO WAS THAT?", true),
                Self::kleya("IGNORE HIM. EVERYONE IGNORES HIM. IT'S KIND OF HIS WHOLE THING."),
            ],
            2 => vec![
                Self::kleya("CAN I TELL YOU SOMETHING? AXIS FOUND ME WHEN I HAD NOTHING. HE GAVE ME A PURPOSE."),
                Self::kleya("THEN HE MADE ME SOMEONE WHO DECIDES WHO GETS TO KEEP THEIRS. I STILL DON'T KNOW IF THAT WAS A GIFT."),
                self.me("WHAT DO YOU WANT, KLEYA?", true),
                Self::kleya("TO WIN. THEN TO SLEEP FOR A YEAR. FOCUS. THEY'RE COMING."),
            ],
            _ => vec![
                Self::syril("SUPERVISOR MEERO DOESN'T KNOW I'M CALLING."),
                Self::syril("I JUST WANTED TO SAY GOOD LUCK. TO BOTH SIDES. IS THAT ALLOWED?"),
                self.me("NO.", true),
                Self::syril("I'LL PUT IT IN A REPORT ANYWAY."),
            ],
        }
    }

    /// After a sector boss falls: their parting words and the next clue.
    pub fn boss_defeat_talk(&self) -> Vec<Line> {
        let k = self.wave_sector_k();
        let mut v = Vec::new();
        match self.sector_rival(k) {
            Some(c) => v.push(Self::npc(CELLS[c].portrait, CELLS[c].leader, CELLS[c].defeat, false)),
            None => {
                v.push(Self::dedra(ISB_DEFEAT, false));
                v.push(Self::dedra("...SYRIL. SYRIL, STOP CLAPPING.", false));
                return v;
            }
        }
        match k {
            0 => {
                v.push(self.rival_says(k, "BUT KNOW THIS. WE ONLY CAME FOR YOU BECAUSE OF A TIP."));
                v.push(self.rival_says(k, "IT SAID YOU WERE ISB."));
                v.push(self.me("A TIP FROM WHO?", false));
                v.push(self.rival_says(k, "ENCRYPTED. VERY GOOD ENCRYPTION. EXPENSIVE ENCRYPTION."));
            }
            1 => {
                v.push(self.rival_says(k, "THAT TIP ABOUT YOU? IT CARRIED AN AUTHENTICATION CODE."));
                v.push(self.rival_says(k, "AXIS'S CODE."));
                v.push(self.me("THAT'S NOT POSSIBLE.", false));
                v.push(self.rival_says(k, "WHO BENEFITS WHEN WE ALL FIGHT? THINK ABOUT IT."));
            }
            2 => {
                v.push(self.rival_says(k, "THE ISB WAS WAITING FOR US. THEY KNEW EVERY MOVE."));
                v.push(self.rival_says(k, "SOMEONE IS LISTENING."));
                v.push(self.me("SOMEONE ON OUR FREQUENCY...", false));
            }
            _ => {}
        }
        v
    }

    pub fn ending_talk(&self) -> Vec<Line> {
        let mut v = Vec::new();
        v.push(Self::kleya("IT'S OVER. EVERY CELL IS ON ONE FREQUENCY. FOR THE FIRST TIME IN YEARS, NOBODY IS SHOUTING."));
        if self.cfg.cell == 1 {
            v.push(self.me("WE GAVE THEM ENEMIES, KLEYA. THEY CHOSE ONE.", true));
            v.push(Self::kleya("YOU'RE NOT GOING TO APOLOGISE, ARE YOU?"));
            v.push(self.me("CALM. CONTROLLED. NO.", true));
        } else {
            v.push(Self::luthen("YOU DID WHAT I COULDN'T. I GAVE THEM ENEMIES. YOU GAVE THEM ONE."));
            v.push(self.me("YOU'RE NEXT ON THE LIST, AXIS.", true));
            v.push(Self::luthen("I'D EXPECT NOTHING LESS. NOW GO. BEFORE THEY START A COMMITTEE."));
        }
        v.push(Self::syril("ISB NOTE: REBELS UNITED. ESTIMATED DURATION: ONE MEETING."));
        v.push(self.me("FIRST MOTION. WHAT DO WE CALL OURSELVES?", true));
        let quitter = if self.cfg.cell == 0 { (P_LUTHEN, "LUTHEN RAEL") } else { (P_SAW, "SAW GERRERA") };
        v.push(Self::npc(quitter.0, quitter.1, "I OBJECT. I AM LEAVING. I AM STARTING MY OWN CELL.", true));
        v
    }

    pub fn death_talk(&self) -> Vec<Line> {
        let n = self.my_call_sign();
        vec![
            Self::kleya(Cow::Owned(format!("{n}? {n}?! {}!!", stretched(&n)))),
            Self::dedra(DEATH_LINE, true),
        ]
    }
}
