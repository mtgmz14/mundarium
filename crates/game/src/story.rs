//! Everything the game says, in Polish and English. The simulation keeps facts; here they become sentences.
//! Polish sentences are built so that names never need another ending.
use crate::ui::{Col, Icon, rgb};
use mundarium_sim::chronicle::{Cause, Clime, Entry, Fact, Fate, Peril};
use mundarium_sim::culture::{Culture, Rule, Tech};
use mundarium_sim::map::{Biome, Ore, Shape, Tree};
use mundarium_sim::model::*;
use mundarium_sim::power::{Group, Power, Refusal};
use mundarium_sim::rail::ride;
use std::sync::atomic::{AtomicU8, Ordering};

static LANG: AtomicU8 = AtomicU8::new(0);
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang { #[default] Pl, En }
pub fn set_lang(l: Lang) { LANG.store(l as u8, Ordering::Relaxed); }
pub fn polish() -> bool { LANG.load(Ordering::Relaxed) == 0 }
/// Picks the text for the current language.
pub fn t(pl: &'static str, en: &'static str) -> &'static str { if polish() { pl } else { en } }
macro_rules! say { ($pl:expr, $en:expr) => { if crate::story::polish() { format!($pl) } else { format!($en) } } }
pub(crate) use say;

/// Number with the noun in the right form: 1 rok, 3 lata, 5 lat.
pub fn count(n: u64, pl: [&'static str; 3], en: [&'static str; 2]) -> String {
    let w = if polish() { if n == 1 { pl[0] } else if (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100)) { pl[1] } else { pl[2] } } else if n == 1 { en[0] } else { en[1] };
    format!("{} {w}", number(n))
}
/// Thousands set apart by a narrow gap.
pub fn number(n: u64) -> String {
    let s = n.to_string();
    if s.len() < 5 { return s; }
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { o.push('\u{a0}'); } o.push(c); }
    o
}
pub fn years(n: u64) -> String { count(n, ["rok", "lata", "lat"], ["year", "years"]) }
pub fn folk(n: u64) -> String { count(n, ["osoba", "osoby", "osób"], ["person", "people"]) }
pub fn year(n: u32) -> String { say!("Rok {n}", "Year {n}") }

pub fn culture(c: Culture) -> &'static str { match c { Culture::Halmar => t("Halmarowie", "Halmar"), Culture::Tazgar => t("Tazgarzy", "Tazgar"), Culture::Yrven => t("Yrvenowie", "Yrven"), Culture::Skarn => t("Skarnowie", "Skarn") } }
fn culture_of(c: Culture) -> &'static str { match c { Culture::Halmar => t("Halmarów", "Halmar"), Culture::Tazgar => t("Tazgarów", "Tazgar"), Culture::Yrven => t("Yrvenów", "Yrven"), Culture::Skarn => t("Skarnów", "Skarn") } }
pub fn culture_line(c: Culture) -> &'static str {
    match c {
        Culture::Halmar => t("Rolnicy z nizin nad rzekami. Liczne rodziny, spichlerze i drogi, wojny o ziemię.", "Farmers of the river plains. Large families, granaries and roads, wars over land."),
        Culture::Tazgar => t("Pasterze stepu. Wędrują za trawą, a w głodnych latach ruszają na najazdy.", "Herders of the steppe. They follow the grass and go raiding in hungry years."),
        Culture::Yrven => t("Strażnicy lasu. Nieliczni i długowieczni. Nie wybaczają wycinania starych drzew.", "Keepers of the forest. Few and long-lived. They never forgive the felling of old trees."),
        Culture::Skarn => t("Kowale z gór. Bogaci w metal, skąpi w chleb, obwarowani i pamiętliwi.", "Smiths of the mountains. Rich in metal, short of bread, walled in and slow to forgive."),
    }
}
/// Checked for readers with colour blindness on dark ground; charts add the sign of the people as well.
pub fn culture_col(c: Culture) -> Col { match c { Culture::Halmar => rgb(0xc98f1f), Culture::Tazgar => rgb(0xc8492f), Culture::Yrven => rgb(0x3f9e6e), Culture::Skarn => rgb(0x5b86d0) } }
pub fn culture_icon(c: Culture) -> Icon { match c { Culture::Halmar => Icon::Halmar, Culture::Tazgar => Icon::Tazgar, Culture::Yrven => Icon::Yrven, Culture::Skarn => Icon::Skarn } }
/// How a state of this people styles itself.
pub fn realm(c: Culture, name: &str) -> String { match c { Culture::Halmar => say!("Królestwo {name}", "Kingdom of {name}"), Culture::Tazgar => say!("Orda {name}", "{name} Horde"), Culture::Yrven => say!("Krąg {name}", "Circle of {name}"), Culture::Skarn => say!("Gildia {name}", "Guild of {name}") } }
pub fn ruler(c: Culture, female: bool) -> &'static str { match (c, female) { (Culture::Halmar, false) => t("Król", "King"), (Culture::Halmar, true) => t("Królowa", "Queen"), (Culture::Tazgar, _) => t("Chan", "Khan"), (Culture::Yrven, false) => t("Starszy kręgu", "Elder"), (Culture::Yrven, true) => t("Starsza kręgu", "Elder"), (Culture::Skarn, false) => t("Mistrz gildii", "Guildmaster"), (Culture::Skarn, true) => t("Mistrzyni gildii", "Guildmistress") } }

pub fn epoch(e: u8) -> &'static str { [t("Epoka Ognisk", "Age of Hearths"), t("Epoka Brązu", "Bronze Age"), t("Epoka Żelaza", "Iron Age"), t("Epoka Prochu", "Age of Powder"), t("Epoka Pary", "Age of Steam")][e.min(4) as usize] }
fn epoch_into(e: u8) -> &'static str { [t("Epokę Ognisk", "Age of Hearths"), t("Epokę Brązu", "Bronze Age"), t("Epokę Żelaza", "Iron Age"), t("Epokę Prochu", "Age of Powder"), t("Epokę Pary", "Age of Steam")][e.min(4) as usize] }
fn epoch_to(e: u8) -> &'static str { [t("Epoki Ognisk", "Age of Hearths"), t("Epoki Brązu", "Bronze Age"), t("Epoki Żelaza", "Iron Age"), t("Epoki Prochu", "Age of Powder"), t("Epoki Pary", "Age of Steam")][e.min(4) as usize] }
pub fn season(s: f32) -> (&'static str, Icon) { match (s.rem_euclid(1.0) * 4.0) as u8 { 0 => (t("wiosna", "spring"), Icon::Flower), 1 => (t("lato", "summer"), Icon::Sun), 2 => (t("jesień", "autumn"), Icon::Leaf), _ => (t("zima", "winter"), Icon::Snow) } }

/// `orchards`: the town has learned to graft and to keep bees.
pub fn job(j: Job, female: bool, c: Culture, orchards: bool) -> &'static str {
    match (j, female) {
        // The forest folk do not just take what grows: they plant and tend it.
        (Job::Forager, false) if c == Culture::Yrven => t("leśny ogrodnik", "forest gardener"), (Job::Forager, true) if c == Culture::Yrven => t("leśna ogrodniczka", "forest gardener"),
        (Job::None, false) => t("bez zajęcia", "no trade"), (Job::None, true) => t("bez zajęcia", "no trade"),
        (Job::Farmer, false) => t("rolnik", "farmer"), (Job::Farmer, true) => t("rolniczka", "farmer"),
        (Job::Forager, false) if orchards => t("sadownik", "orchardist"), (Job::Forager, true) if orchards => t("sadowniczka", "orchardist"),
        (Job::Forager, false) => t("zbieracz", "forager"), (Job::Forager, true) => t("zbieraczka", "forager"),
        (Job::Hunter, false) => t("myśliwy", "hunter"), (Job::Hunter, true) => t("łowczyni", "huntress"),
        (Job::Fisher, false) => t("rybak", "fisher"), (Job::Fisher, true) => t("rybaczka", "fisher"),
        (Job::Herder, false) => t("pasterz", "herder"), (Job::Herder, true) => t("pasterka", "herder"),
        (Job::Woodcutter, false) => t("drwal", "woodcutter"), (Job::Woodcutter, true) => t("drwalka", "woodcutter"),
        (Job::Miner, false) => t("górnik", "miner"), (Job::Miner, true) => t("górniczka", "miner"),
        (Job::Builder, false) => t("budowniczy", "builder"), (Job::Builder, true) => t("budownicza", "builder"),
        (Job::Smith, false) => t("kowal", "smith"), (Job::Smith, true) => t("kowalka", "smith"),
        (Job::Artisan, false) => t("rzemieślnik", "artisan"), (Job::Artisan, true) => t("rzemieślniczka", "artisan"),
        (Job::Trader, false) => t("kupiec", "trader"), (Job::Trader, true) => t("kupcowa", "trader"),
        (Job::Scholar, false) => t("uczony", "scholar"), (Job::Scholar, true) => t("uczona", "scholar"),
        (Job::Healer, false) => t("uzdrowiciel", "healer"), (Job::Healer, true) => t("uzdrowicielka", "healer"),
        (Job::Soldier, false) => t("żołnierz", "soldier"), (Job::Soldier, true) => t("żołnierka", "soldier"),
        (Job::Leader, false) => t("przywódca", "leader"), (Job::Leader, true) => t("przywódczyni", "leader"),
    }
}
/// What a person is known as: children are children, not people without a trade.
pub fn calling(d: &mundarium_sim::view::PersonDetail) -> &'static str {
    match d.age {
        a if a < 2.0 => t("niemowlę", "infant"),
        a if a < 14.0 => if d.female { t("dziewczynka", "girl") } else { t("chłopiec", "boy") },
        a if a >= 68.0 && d.job == Job::None => if d.female { t("staruszka", "elder") } else { t("starzec", "elder") },
        _ => job(d.job, d.female, d.culture, d.orchards),
    }
}
/// Name of a trade as a group, for the card of a town.
pub fn trade(j: Job, c: Culture, orchards: bool) -> &'static str { match j { Job::None => t("Bez zajęcia", "No trade"), Job::Forager if c == Culture::Yrven => t("Ogrodnicy lasu", "Gardeners"), Job::Farmer => t("Rolnicy", "Farmers"), Job::Forager if orchards => t("Sadownicy", "Orchardists"), Job::Forager => t("Zbieracze", "Foragers"), Job::Hunter => t("Myśliwi", "Hunters"), Job::Fisher => t("Rybacy", "Fishers"), Job::Herder => t("Pasterze", "Herders"), Job::Woodcutter => t("Drwale", "Woodcutters"), Job::Miner => t("Górnicy", "Miners"), Job::Builder => t("Budowniczowie", "Builders"), Job::Smith => t("Kowale", "Smiths"), Job::Artisan => t("Rzemieślnicy", "Artisans"), Job::Trader => t("Kupcy", "Traders"), Job::Scholar => t("Uczeni", "Scholars"), Job::Healer => t("Uzdrowiciele", "Healers"), Job::Soldier => t("Żołnierze", "Soldiers"), Job::Leader => t("Przywódcy", "Leaders") } }
pub fn doing(d: &mundarium_sim::view::PersonDetail) -> &'static str {
    if let Some(e) = d.errand && matches!(d.plan, Plan::Party | Plan::Join) { return errand(e); }
    if d.age < 14.0 && matches!(d.plan, Plan::None | Plan::Stroll | Plan::Work | Plan::Meet) {
        return if d.age < 2.0 { t("Pod opieką rodziny", "In the family's care") } else { t("Bawi się", "Playing") };
    }
    match d.plan {
        Plan::Flee => t("Ucieka", "Running for their life"), Plan::Fight => t("Walczy", "Fighting"), Plan::Douse => t("Gasi pożar", "Putting out a fire"), Plan::Sleep if d.task == 0 => t("Idzie spać", "Going to bed"), Plan::Sleep => t("Śpi", "Asleep"), Plan::Swim => t("Przepływa rzekę", "Swimming across a river"), Plan::Haul => t("Niesie ładunek", "Carrying a load"), Plan::Trade => t("W drodze z towarem", "Travelling with goods"), Plan::Net => t("Łowi na morzu", "Fishing at sea"), Plan::Raft => t("Wraca łodzią do domu", "Coming home by boat"),
        Plan::Meet => t("Rozmawia", "Talking"), Plan::Pray => t("Modli się", "Praying"), Plan::Stroll => t("Spaceruje", "Taking a walk"), Plan::Party | Plan::Join => t("W drodze", "On the way"),
        Plan::Work => match (d.task, d.job) {
            (0, _) => t("Pracuje w polu", "Working in the field"),
            (1, _) => if d.culture == Culture::Yrven { t("Dogląda leśnego ogrodu", "Tending the forest garden") } else if d.orchards { t("Pracuje w sadzie", "Working in the orchard") } else { t("Zbiera jagody i zioła", "Gathering berries and herbs") },
            (2, _) => t("Tropi zwierzynę", "Tracking game"), (3, _) => t("Łowi ryby", "Fishing"), (4, _) => t("Pasie stado", "Tending the herd"),
            (5, _) => if d.culture == Culture::Yrven { t("Zbiera chrust", "Gathering fallen branches") } else { t("Ścina drzewa", "Felling trees") },
            (6, _) => t("Kopie w skale", "Digging into rock"), (7, _) => t("Buduje", "Building"), (9, _) => t("Ćwiczy", "Drilling"),
            (_, Job::Smith) => t("Kuje narzędzia", "Forging tools"), (_, Job::Artisan | Job::Trader) => t("Wyrabia towary", "Making wares"),
            (_, Job::Scholar) => t("Czyta i pisze", "Reading and writing"), (_, Job::Healer) => t("Dogląda chorych", "Caring for the sick"), _ => t("Pracuje", "Working"),
        },
        Plan::Ride => match d.task { ride::OUT => t("Idzie na pociąg", "Walking to the train"), ride::WAIT | ride::WAIT_BACK => t("Czeka na pociąg", "Waiting for a train"), ride::ABOARD => t("Jedzie pociągiem", "On a train"), ride::BACK => t("Wraca na dworzec", "Walking back to the station"), ride::HOMEWARD => t("Wraca pociągiem do domu", "Riding a train home"), ride::AIR => t("Idzie do sterowca", "Walking to an airship"), ride::WAIT_AIR => t("Czeka na odlot sterowca", "Waiting for an airship"), _ => t("Zwiedza inne miasto", "Seeing another town") },
        Plan::None => t("Odpoczywa", "Resting"),
    }
}
pub fn errand(e: Errand) -> &'static str { match e { Errand::Conquer => t("Maszeruje na wojnę", "Marching to war"), Errand::Raid => t("Jedzie na najazd", "Riding on a raid"), Errand::Defend => t("Broni osady", "Defending the town"), Errand::Settle => t("Szuka miejsca na nową osadę", "Looking for a place to settle"), Errand::Move => t("Wędruje z obozem", "Moving with the camp"), Errand::Refuge => t("Szuka schronienia", "Seeking refuge"), Errand::Home => t("Wraca do domu", "Going home"), Errand::Scout => t("Szuka obcych ludów", "Looking for strangers") } }
pub fn traits(f: u16, female: bool) -> Vec<&'static str> {
    let all: [(u16, &str, &str, &str); 16] = [(tr::BRAVE, "odważny", "odważna", "brave"), (tr::TIMID, "płochliwy", "płochliwa", "timid"), (tr::DILIGENT, "pracowity", "pracowita", "diligent"), (tr::LAZY, "leniwy", "leniwa", "lazy"), (tr::CLEVER, "bystry", "bystra", "clever"), (tr::KIND, "życzliwy", "życzliwa", "kind"), (tr::CRUEL, "okrutny", "okrutna", "cruel"), (tr::AMBITIOUS, "ambitny", "ambitna", "ambitious"), (tr::GREEDY, "chciwy", "chciwa", "greedy"), (tr::DEVOUT, "pobożny", "pobożna", "devout"), (tr::HARDY, "krzepki", "krzepka", "hardy"), (tr::FRAIL, "wątły", "wątła", "frail"), (tr::CHARMING, "ujmujący", "ujmująca", "charming"), (tr::CURIOUS, "ciekawski", "ciekawska", "curious"), (tr::WRATHFUL, "porywczy", "porywcza", "wrathful"), (tr::CALM, "opanowany", "opanowana", "calm")];
    all.into_iter().filter(|a| f & a.0 != 0).map(|a| if polish() { if female { a.2 } else { a.1 } } else { a.3 }).collect()
}
pub fn good(g: Good) -> (&'static str, Icon) { match g { Good::Food => (t("Żywność", "Food"), Icon::Food), Good::Wood => (t("Drewno", "Wood"), Icon::Wood), Good::Stone => (t("Kamień", "Stone"), Icon::Stone), Good::Ore => (t("Ruda", "Ore"), Icon::Ore), Good::Tools => (t("Narzędzia", "Tools"), Icon::Tools), Good::Wares => (t("Wyroby", "Wares"), Icon::Wares) } }
/// What a building is called. The herders live in tents until they learn to build with bricks.
pub fn building(k: Kind, c: Culture, epoch: u8) -> &'static str {
    let tent = c == Culture::Tazgar && epoch < 2;
    match k {
        Kind::Hall => match c { _ if tent => t("Jurta wodza", "Chief's yurt"), Culture::Tazgar => t("Dom wodza", "Chief's house"), Culture::Yrven => t("Dom rady", "Council house"), Culture::Skarn => t("Sala gildii", "Guildhall"), _ => t("Ratusz", "Town hall") },
        Kind::House => if tent { t("Jurta", "Yurt") } else { t("Dom", "House") },
        Kind::Granary => t("Spichlerz", "Granary"), Kind::Smithy => t("Kuźnia", "Smithy"), Kind::Craft => t("Warsztat", "Workshop"), Kind::Market => t("Targ", "Market"), Kind::Barracks => t("Koszary", "Barracks"), Kind::Shrine => t("Świątynia", "Shrine"), Kind::School => t("Szkoła", "School"), Kind::Dock => t("Przystań", "Dock"), Kind::Mine => t("Kopalnia", "Mine"), Kind::Mill => t("Młyn", "Mill"),
        Kind::Tower => t("Wieża", "Tower"), Kind::Wall => t("Mur", "Wall"), Kind::Gate => t("Brama", "Gate"), Kind::Factory => t("Fabryka", "Factory"), Kind::Monument => t("Pomnik ofiar", "Memorial"), Kind::Station => t("Dworzec", "Station"),
        Kind::Wonder => wonder(c),
    }
}
/// The great work of a people.
pub fn wonder(c: Culture) -> &'static str {
    match c { Culture::Halmar => t("Katedra Żniw", "Harvest Cathedral"), Culture::Tazgar => t("Spiżowy Rumak", "Bronze Steed"), Culture::Yrven => t("Drzewo Przodków", "Tree of the Ancestors"), Culture::Skarn => t("Kamienny Strażnik", "Stone Guardian") }
}
/// The first building of its kind, as something that a town puts up.
fn novelty(k: Kind) -> &'static str {
    match k {
        Kind::Granary => t("pierwszy spichlerz", "the first granary"), Kind::Smithy => t("pierwszą kuźnię", "the first smithy"), Kind::Market => t("pierwszy targ", "the first market"), Kind::Shrine => t("pierwszą świątynię", "the first shrine"),
        Kind::School => t("pierwszą szkołę", "the first school"), Kind::Dock => t("pierwszą przystań", "the first landing stage"), Kind::Mill => t("pierwszy młyn", "the first mill"), Kind::Gate => t("pierwszy mur obronny", "the first town wall"),
        Kind::Factory => t("pierwszą fabrykę", "the first factory"), Kind::Station => t("pierwszy dworzec", "the first railway station"), _ => t("coś nowego", "something new"),
    }
}
pub fn beast(b: Beast) -> &'static str { match b { Beast::Deer => t("Jeleń", "Deer"), Beast::Bison => t("Bizon", "Bison"), Beast::Goat => t("Koza górska", "Mountain goat"), Beast::Boar => t("Dzik", "Boar"), Beast::Wolf => t("Wilk", "Wolf"), Beast::Bear => t("Niedźwiedź", "Bear"), Beast::Sheep => t("Owca", "Sheep"), Beast::Cattle => t("Bydło", "Cattle"), Beast::Horse => t("Koń", "Horse") } }
pub fn tech(k: Tech) -> &'static str {
    match k {
        Tech::Farming => t("Uprawa roli", "Farming"), Tech::Herding => t("Hodowla", "Herding"), Tech::Pottery => t("Garncarstwo", "Pottery"), Tech::Carpentry => t("Ciesielstwo", "Carpentry"), Tech::Healing => t("Zielarstwo", "Herbalism"),
        Tech::Bronze => t("Odlewanie brązu", "Bronze casting"), Tech::Wheel => t("Koło", "The wheel"), Tech::Writing => t("Pismo", "Writing"), Tech::Sailing => t("Żeglarstwo", "Sailing"), Tech::Masonry => t("Murarstwo", "Masonry"),
        Tech::Iron => t("Wytop żelaza", "Iron smelting"), Tech::Rotation => t("Płodozmian", "Crop rotation"), Tech::Mills => t("Młyny", "Mills"), Tech::Law => t("Prawo", "Law"), Tech::Medicine => t("Medycyna", "Medicine"),
        Tech::Powder => t("Proch", "Gunpowder"), Tech::Printing => t("Druk", "Printing"), Tech::Banking => t("Bankowość", "Banking"), Tech::Bastions => t("Bastiony", "Bastions"), Tech::Navigation => t("Nawigacja", "Navigation"),
        Tech::Steam => t("Maszyna parowa", "Steam engine"), Tech::Factories => t("Fabryki", "Factories"), Tech::Fertiliser => t("Nawozy", "Fertiliser"), Tech::Vaccines => t("Szczepionki", "Vaccines"), Tech::Railways => t("Koleje", "Railways"),
        Tech::Telegraph => t("Telegraf", "Telegraph"), Tech::Electricity => t("Elektryczność", "Electricity"), Tech::Airships => t("Sterowce", "Airships"),
    }
}
/// What an invention changes in the world. Every line stands for something that the simulation really does.
pub fn gives(k: Tech) -> &'static str {
    match k {
        Tech::Farming => t("Pola dają zboże.", "Fields give grain."),
        Tech::Herding => t("Osady trzymają własne stada: mleko i wełna.", "Towns keep herds of their own for milk and wool."),
        Tech::Pottery => t("Spichlerze przechowują zapasy na zimę.", "Granaries keep food through the winter."),
        Tech::Carpentry => t("Domy powstają szybciej.", "Houses are built faster."),
        Tech::Healing => t("Uzdrowiciele leczą chorych.", "Healers look after the sick."),
        Tech::Bronze => t("Kopalnie i kuźnie, a z nich narzędzia.", "Mines and smithies, and tools from them."),
        Tech::Wheel => t("Kupcy z wozami i drogi między osadami.", "Merchants with carts, and roads between towns."),
        Tech::Writing => t("Szkoły i uczeni przyspieszają odkrycia.", "Schools and scholars speed up discoveries."),
        Tech::Sailing => t("Przystanie, łodzie i rejsy za morze.", "Landing stages, boats and voyages overseas."),
        Tech::Masonry => t("Mury obronne i brukowane drogi.", "Town walls and paved roads."),
        Tech::Iron => t("Głębsze kopalnie i lepsze pługi.", "Deeper mines and better ploughs."),
        Tech::Rotation => t("Pola krócej odpoczywają i więcej rodzą.", "Fields rest less and yield more."),
        Tech::Mills => t("Młyny: więcej chleba z tych samych zbiorów.", "Mills: more bread from the same harvest."),
        Tech::Law => t("Państwo sięga dalej, a bunty są rzadsze.", "The state reaches farther and revolts are rarer."),
        Tech::Medicine => t("Dłuższe życie i mniej zmarłych dzieci.", "Longer lives, and fewer children die."),
        Tech::Powder => t("Strzelby i armaty zamiast łuków.", "Guns and cannon instead of bows."),
        Tech::Printing => t("Uczeni pracują o połowę szybciej.", "Scholars work half as fast again."),
        Tech::Banking => t("Kupcy wożą większe ładunki.", "Merchants carry larger loads."),
        Tech::Bastions => t("Mury znacznie lepiej chronią obrońców.", "Walls protect their defenders far better."),
        Tech::Navigation => t("Większe połowy i nowe nasiona zza morza.", "Bigger catches, and new seeds from overseas."),
        Tech::Steam => t("Parowce, głębsze kopalnie, szybsza praca.", "Steamships, deeper mines, faster work."),
        Tech::Factories => t("Fabryki wytwarzają towary i narzędzia.", "Factories turn out wares and tools."),
        Tech::Fertiliser => t("Pola rodzą o wiele więcej.", "Fields yield far more."),
        Tech::Vaccines => t("Zarazy słabną, ludzie żyją dłużej.", "Plagues lose their power and people live longer."),
        Tech::Railways => t("Pociągi wożą ludzi i towary.", "Trains carry people and goods."),
        Tech::Telegraph => t("Państwo i kupcy sięgają dalej, bunty rzadsze.", "State and merchants reach farther, revolts are rarer."),
        Tech::Electricity => t("Latarnie na ulicach, szybsza praca i nauka.", "Street lamps, faster work and study."),
        Tech::Airships => t("Sterowce lecą za góry i morza, a w wojnie zrzucają bomby.", "Airships cross mountains and seas, and drop bombs in war."),
    }
}
pub fn biome(b: Biome) -> &'static str { match b { Biome::Deep => t("Głębia", "Deep sea"), Biome::Sea => t("Morze", "Sea"), Biome::Lake => t("Jezioro", "Lake"), Biome::River => t("Rzeka", "River"), Biome::Beach => t("Plaża", "Beach"), Biome::Meadow => t("Łąka", "Meadow"), Biome::Steppe => t("Step", "Steppe"), Biome::Savanna => t("Sawanna", "Savanna"), Biome::Desert => t("Pustynia", "Desert"), Biome::Forest => t("Las", "Forest"), Biome::Taiga => t("Tajga", "Taiga"), Biome::Jungle => t("Dżungla", "Jungle"), Biome::Swamp => t("Bagno", "Swamp"), Biome::Tundra => t("Tundra", "Tundra"), Biome::Rock => t("Skały", "Rock"), Biome::Snow => t("Wieczny śnieg", "Eternal snow"), Biome::Ash => t("Popiół", "Ash") } }
pub fn tree(k: Tree) -> &'static str { match k { Tree::None => "", Tree::Oak => t("dąb", "oak"), Tree::Birch => t("brzoza", "birch"), Tree::Pine => t("sosna", "pine"), Tree::Palm => t("palma", "palm"), Tree::Jungle => t("drzewo tropikalne", "tropical tree"), Tree::Acacia => t("akacja", "acacia"), Tree::Cactus => t("kaktus", "cactus"), Tree::Willow => t("wierzba", "willow"), Tree::Dead => t("martwe drzewo", "dead tree") } }
pub fn ore(o: Ore) -> &'static str { match o { Ore::None => "", Ore::Copper => t("miedź", "copper"), Ore::Iron => t("żelazo", "iron"), Ore::Coal => t("węgiel", "coal"), Ore::Gold => t("złoto", "gold"), Ore::Star => t("gwiezdny metal", "star metal") } }
pub fn shape(s: Shape) -> &'static str { match s { Shape::Continent => t("Kontynent", "Continent"), Shape::Twins => t("Dwa lądy", "Two lands"), Shape::Archipelago => t("Archipelag", "Archipelago"), Shape::InnerSea => t("Morze śródlądowe", "Inland sea"), Shape::Highlands => t("Wyżyny", "Highlands") } }

pub fn peril(p: Peril) -> (&'static str, Icon) {
    match p {
        Peril::Fire => (t("pożar", "fire"), Icon::Fire), Peril::Flood => (t("powódź", "flood"), Icon::Flood), Peril::Tsunami => (t("fala tsunami", "tsunami"), Icon::Flood), Peril::Storm => (t("burza", "storm"), Icon::Storm), Peril::Tornado => (t("tornado", "tornado"), Icon::Tornado), Peril::Quake => (t("trzęsienie ziemi", "earthquake"), Icon::Quake),
        Peril::Volcano => (t("wybuch wulkanu", "volcanic eruption"), Icon::Volcano), Peril::Meteor => (t("upadek meteorytu", "meteorite impact"), Icon::Meteor), Peril::Plague => (t("zaraza", "plague"), Icon::Plague), Peril::Famine => (t("głód", "famine"), Icon::Food), Peril::Bomb => (t("bombardowanie", "bombing"), Icon::Bomb), Peril::Atom => (t("wybuch atomowy", "atomic blast"), Icon::Atom),
        Peril::Beam => (t("słoneczna lanca", "sun lance"), Icon::Lance), Peril::Gas => (t("czarna mgła", "black mist"), Icon::Mist), Peril::Radiation => (t("skażenie", "radiation"), Icon::Radiation), Peril::Frost => (t("mróz", "frost"), Icon::Snow), Peril::War => (t("wojna", "war"), Icon::Swords), Peril::Drought => (t("susza", "drought"), Icon::Drought),
    }
}
/// Why a war is declared.
fn cause(c: Cause) -> &'static str { match c { Cause::Border => t("spór o ziemię", "disputed land"), Cause::Raid => t("najazdy", "raids"), Cause::Forest => t("wycięty święty las", "a felled sacred grove"), Cause::Hunger => t("głód", "hunger"), Cause::Conquest => t("żądza podbojów", "lust for conquest"), Cause::Betrayal => t("zdrada", "betrayal"), Cause::Liberation => t("rodacy pod obcą władzą", "kin under foreign rule"), Cause::Revenge => t("zemsta", "revenge"), Cause::Ore => t("złoża rudy", "ore deposits"), Cause::Discord => t("zasiana niezgoda", "sown discord"), Cause::Slain => t("zabici rodacy", "slain kin"), Cause::Alliance => t("obrona sojusznika", "defence of an ally") } }
/// How a ruler died, inside a sentence.
fn died(f: Fate, female: bool) -> String {
    let g = |m: &'static str, w: &'static str| if female { w } else { m };
    match f {
        Fate::Age => t("umiera ze starości", "dies of old age").into(), Fate::Hunger => t("umiera z głodu", "dies of hunger").into(), Fate::Illness => t("umiera z choroby", "dies of an illness").into(), Fate::Battle => t("ginie w bitwie", "falls in battle").into(),
        Fate::Wound => t("umiera od ran", "dies of wounds").into(), Fate::Beast => t("ginie rozszarpany przez zwierzę", "is killed by a wild beast").replace("rozszarpany", g("rozszarpany", "rozszarpana")), Fate::Birth => t("umiera przy porodzie", "dies in childbirth").into(), Fate::Sudden => t("umiera po krótkiej chorobie", "dies after a short illness").into(),
        Fate::Peril(p) => { let p = peril(p).0; say!("ginie (przyczyna: {p})", "is killed ({p})") }
    }
}
pub fn lower(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default() }
/// The same words at the beginning of a sentence.
pub fn upper(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }

/// One entry of the chronicle: picture, headline and the whole sentence.
pub fn tell(e: &Entry) -> (Icon, String) {
    let near = |n: &String| if n.is_empty() { t("Pustkowie", "Wilderness").to_string() } else { n.clone() };
    let toll = |d: u32| if d == 0 { t(" Bez ofiar.", " No one died.").to_string() } else { say!(" Ofiary: {d}.", " Dead: {d}.") };
    match &e.fact {
        Fact::Arrival { culture: c, town } => (culture_icon(*c), { let n = culture(*c); say!("{n} zakładają swoją pierwszą osadę: {town}.", "The {n} found their first settlement: {town}.") }),
        Fact::Newcomers { culture: c, town } => (culture_icon(*c), { let n = culture(*c); say!("Nowi {n} zakładają osadę: {town}.", "More {n} arrive and found {town}.") }),
        Fact::TownFounded { town, state, colony, .. } => (Icon::Town, if *colony { say!("{state} zakłada nową osadę: {town}.", "{state} founds a new settlement: {town}.") } else { say!("Powstaje osada {town}.", "The settlement of {town} is founded.") }),
        Fact::TownMoved { town } => (Icon::Tazgar, say!("Obóz {town} rusza na nowe pastwiska.", "The camp of {town} leaves for new pastures.")),
        Fact::TownLost { town, peril: Some(p) } => (Icon::Ruin, { let p = peril(*p).0; say!("Osada {town} przestaje istnieć. Przyczyna: {p}.", "The settlement of {town} is no more. Cause: {p}.") }),
        Fact::TownLost { town, peril: None } => (Icon::Ruin, say!("Osada {town} pustoszeje.", "The settlement of {town} stands empty.")),
        Fact::TownTaken { town, by, from } => (Icon::Swords, say!("{by} zdobywa osadę {town}. Dotąd rządziło tu państwo {from}.", "{by} captures {town} from {from}.")),
        Fact::TownSacked { town, by } => (Icon::Fire, say!("{by} łupi osadę {town} i zostawia ją w ogniu.", "{by} plunders {town} and leaves it burning.")),
        Fact::TownFreed { town, state, from } => (Icon::Banner, say!("Osada {town} wraca do swoich i przyłącza się do państwa {state}. Kończy się władza państwa {from}.", "{town} returns to its kin in {state}. The rule of {from} is over.")),
        Fact::StateFell { state, years: y } => (Icon::Ruin, { let y = years((*y).max(1) as u64); say!("Upada państwo {state}. Przetrwało {y}.", "{state} falls after {y}.") }),
        Fact::Epoch { state, epoch: k, first: true } => (Icon::Star, { let k = epoch_into(*k); say!("{state} jako pierwsze państwo świata wkracza w {k}.", "{state} is the first in the world to enter the {k}.") }),
        Fact::Epoch { state, epoch: k, .. } => (Icon::Skill, { let k = epoch_into(*k); say!("Państwo {state} wkracza w {k}.", "{state} enters the {k}.") }),
        Fact::DarkAge { state, epoch: k } => (Icon::Moon, { let k = epoch_to(*k); say!("Wieki ciemne. Państwo {state} traci wiedzę i cofa się do {k}.", "Dark ages. {state} loses its knowledge and falls back to the {k}.") }),
        Fact::Crowned { name, state, rule, .. } => (Icon::Crown, match rule { Rule::Dynasty => say!("{name} obejmuje tron państwa {state}.", "{name} takes the throne of {state}."), Rule::Horde => say!("{name} staje na czele ordy {state}.", "{name} takes the lead of the {state} horde."), Rule::Council => say!("Krąg {state} wybiera na przewodnictwo: {name}.", "The circle of {state} chooses {name} to lead."), Rule::Guild => say!("Gildie państwa {state} oddają władzę w ręce: {name}.", "The guilds of {state} elect {name}.") }),
        Fact::LeaderDied { name, state, age, fate: f, female } => (Icon::Grave, { let (f, a) = (died(*f, *female), years(*age as u64)); if polish() { format!("{name}, {} państwa {state}, {f}. Wiek: {a}.", if *female { "władczyni" } else { "władca" }) } else { format!("{name}, ruler of {state}, {f} at the age of {age}.") } }),
        Fact::Split { state, parts } => (Icon::Discord, { let p = count(*parts as u64, ["część", "części", "części"], ["part", "parts"]); say!("Państwo {state} rozpada się na {p}.", "{state} breaks into {p}.") }),
        Fact::SeatMoved { state, from, to } => (Icon::Crown, say!("Państwo {state} przenosi stolicę. Zamiast: {from}. Teraz: {to}.", "{state} moves its capital from {from} to {to}.")),
        Fact::Seceded { town, state, from } => (Icon::Crown, say!("Osadnicy z {town} nie chcą słuchać nikogo z daleka. Odchodzą od państwa {from} i zakładają własne: {state}.", "The settlers of {town} will not be ruled from afar. They leave {from} and found a state of their own: {state}.")),
        Fact::United { state, joined } => (Icon::Handshake, say!("Państwo {joined} przyłącza się do państwa {state}.", "{joined} joins {state}.")),
        Fact::War { a, b, cause: c, over } => (Icon::Swords, { let c = cause(*c); let mut s = say!("{a} wypowiada wojnę państwu {b}. Powód: {c}.", "{a} declares war on {b}. Reason: {c}."); if !over.is_empty() { s += &say!(" Cel: osada {over}.", " Goal: {over}."); } s }),
        Fact::Peace { a, b, winner, years: y, dead } => (Icon::Peace, { let y = years((*y).max(1) as u64); let mut s = say!("{a} i {b} zawierają pokój. Wojna trwała {y}.", "{a} and {b} make peace. The war lasted {y}."); if let Some(w) = winner { s += &say!(" Zwycięża {w}.", " {w} prevails."); } s + &toll(*dead) }),
        Fact::Alliance { a, b } => (Icon::Handshake, say!("{a} i {b} zawierają sojusz.", "{a} and {b} form an alliance.")),
        Fact::AllianceBroken { a, b } => (Icon::Discord, say!("{a} i {b} zrywają sojusz.", "The alliance of {a} and {b} is broken.")),
        Fact::Battle { near: n, winner, loser, dead } => (Icon::Swords, { let n = near(n); say!("Bitwa ({n}): {winner} pokonuje wojska państwa {loser}.", "Battle of {n}: {winner} defeats {loser}.") + &toll(*dead) }),
        Fact::Raid { by, town, .. } => (Icon::Beast, say!("{by} najeżdża osadę {town} i zabiera zapasy.", "{by} raids {town} and carries off its stores.")),
        Fact::Revolt { town, state } => (Icon::Fire, say!("Osada {town} buntuje się i odrzuca władzę państwa {state}.", "{town} revolts and casts off the rule of {state}.")),
        Fact::Coup { state, name, .. } => (Icon::Crown, say!("Przewrót w państwie {state}. Władzę przejmuje {name}.", "Coup in {state}: {name} seizes power.")),
        Fact::RailOpened { from, to, state, first: true } => (Icon::Train, say!("Pierwsza kolej na świecie. Pociągi państwa {state} jadą z {from} do {to}.", "The first railway in the world. The trains of {state} run from {from} to {to}.")),
        Fact::RailOpened { from, to, .. } => (Icon::Train, say!("Rusza kolej: {from} – {to}.", "A railway opens: {from} – {to}.")),
        Fact::TrainLost { from, to, near: n, dead, peril: p } => (Icon::Train, {
            let mut s = say!("Pociąg na linii {from} – {to} wypada z torów.", "A train of the line {from} – {to} is derailed.");
            if !n.is_empty() { s += &say!(" Miejsce: {n}.", " Near {n}."); }
            if let Some(p) = p { let p = peril(*p).0; s += &say!(" Przyczyna: {p}.", " Cause: {p}."); }
            s + &toll(*dead)
        }),
        Fact::AirshipFlew { state, name, from, to, first: true } => (Icon::Airship, say!("Pierwszy sterowiec na świecie wzbija się w powietrze. „{name}” państwa {state} leci z {from} do {to}.", "The first airship in the world takes to the air. The “{name}” of {state} flies from {from} to {to}.")),
        Fact::AirshipFlew { state, name, from, to, .. } => (Icon::Airship, say!("Nowy sterowiec państwa {state}, „{name}”, leci z {from} do {to}.", "The “{name}”, a new airship of {state}, flies from {from} to {to}.")),
        Fact::AirshipLost { state, name, near: n, dead, peril: p } => (Icon::Airship, {
            let p = match p { Peril::War => t("ostrzał z ziemi", "gunfire from the ground"), /* It is the lightning in it that a ship full of gas has to fear. */ Peril::Storm => t("piorun", "lightning"), p => peril(*p).0 };
            let mut s = say!("Sterowiec „{name}” państwa {state} staje w ogniu i spada.", "The airship “{name}” of {state} catches fire and falls.");
            if !n.is_empty() { s += &say!(" Miejsce: {n}.", " Near {n}."); }
            s + &say!(" Przyczyna: {p}.", " Cause: {p}.") + &toll(*dead)
        }),
        Fact::AirRaid { by, name, town, dead, ruins } => (Icon::Airship, {
            let mut s = say!("Sterowiec „{name}” państwa {by} zrzuca bomby na osadę {town}.", "The airship “{name}” of {by} bombs {town}.");
            if *ruins > 0 { let r = count(*ruins as u64, ["budynek", "budynki", "budynków"], ["building", "buildings"]); s += &say!(" W gruzach: {r}.", " In ruins: {r}."); }
            s + &toll(*dead)
        }),
        Fact::PlagueBegan { town } => (Icon::Plague, say!("W osadzie {town} wybucha zaraza.", "A plague breaks out in {town}.")),
        Fact::PlagueEnded { dead } => (Icon::Heart, t("Zaraza wygasa.", "The plague dies down.").to_string() + &toll(*dead)),
        Fact::Famine { town } => (Icon::Food, say!("W osadzie {town} panuje głód.", "Famine in {town}.")),
        Fact::Exodus { town, count: n, peril: p } => (Icon::People, { let (p, n) = (peril(*p).0, folk(*n as u64)); say!("Z osady {town} ucieka {n}. Powód: {p}.", "{n} flee {town}. Reason: {p}.") }),
        Fact::Disaster { peril: p, near: n, dead } => { let (name, i) = peril(*p); let (name, n) = (upper(name), near(n)); (i, say!("{name}. Najbliższa osada: {n}.", "{name} near {n}.") + &toll(*dead)) }
        Fact::Memorial { town, peril: p } => (Icon::Grave, { let p = peril(*p).0; say!("Osada {town} stawia pomnik ofiar. Co się wydarzyło: {p}.", "{town} raises a memorial to those lost: {p}.") }),
        Fact::Genius { name, town, .. } => (Icon::Inspire, say!("W osadzie {town} objawia się rzadki talent: {name}.", "A rare talent in {town}: {name}.")),
        Fact::PeopleGone { culture: c } => (Icon::Skull, { let c = culture_of(*c); say!("Umiera ostatnia osoba z ludu {c}.", "The last of the {c} is gone.") }),
        Fact::Eruption { near: n } => (Icon::Volcano, { let n = near(n); say!("Budzi się wulkan. Najbliższa osada: {n}.", "A volcano awakens near {n}.") }),
        Fact::Miracle { town } => (Icon::Favour, say!("W osadzie {town} mówią o cudzie.", "{town} speaks of a miracle.")),
        Fact::Contact { a, b, friendly } => (if *friendly { Icon::Handshake } else { Icon::Discord }, if *friendly { say!("{a} i {b} spotykają się po raz pierwszy i wymieniają dary.", "{a} and {b} meet for the first time and exchange gifts.") } else { say!("{a} i {b} spotykają się po raz pierwszy. Rozstają się w gniewie.", "{a} and {b} meet for the first time and part in anger.") }),
        Fact::Idea { state, tech: k, from } => { let k = lower(tech(*k)); match from { None => (Icon::Skill, say!("{state} jako pierwsze państwo świata poznaje nową rzecz: {k}.", "{state} is the first in the world to discover {k}.")), Some(from) => (Icon::Skill, say!("{state} uczy się od sąsiadów. Co: {k}. Od kogo: {from}.", "{state} learns {k} from {from}.")) } }
        Fact::Mauled { town, bear } => if *bear { (Icon::Pack, say!("Niedźwiedź zabija kogoś z osady {town}.", "A bear kills someone from {town}.")) } else { (Icon::Pack, say!("Wilki zabijają kogoś z osady {town}.", "Wolves kill someone from {town}.")) },
        Fact::RiverTurned { near: n, lake } => { let n = near(n); (Icon::Spring, if *lake { say!("Rzeka spiętrza się w jezioro i szuka nowego koryta. Najbliższa osada: {n}.", "A river backs up into a lake and seeks a new bed near {n}.") } else { say!("Rzeka zmienia koryto. Najbliższa osada: {n}.", "A river changes its course near {n}.") }) }
        Fact::Havoc { peril: p, near: n, dead, ruins } => { let (name, i) = peril(*p); let (name, n, r) = (upper(name), near(n), count(*ruins as u64, ["budynek", "budynki", "budynków"], ["building", "buildings"])); (i, say!("{name}. Najbliższa osada: {n}. W gruzach: {r}.", "{name} near {n}. In ruins: {r}.") + &toll(*dead)) }
        Fact::ClimeBegan { clime } => match clime {
            Clime::Cold => (Icon::Snow, t("Nadchodzą chłodne lata. Zima trwa dłużej, a pola dają mniej.", "Cold years set in. Winters last longer and fields yield less.").into()),
            Clime::Warm => (Icon::Sun, t("Nadchodzą ciepłe lata. Zboże dojrzewa wcześniej.", "Warm years set in. Grain ripens sooner.").into()),
            Clime::Dry => (Icon::Drought, t("Nadchodzą suche lata. Pola dają mniej, a lasy łatwo się palą.", "Dry years set in. Fields yield less and forests burn easily.").into()),
            Clime::Wet => (Icon::Rain, t("Nadchodzą mokre lata. Rzeki częściej wylewają.", "Wet years set in. Rivers flood more often.").into()),
        },
        Fact::ClimeEnded { clime, years: y } => {
            let y = years((*y).max(1) as u64);
            match clime {
                Clime::Cold => (Icon::Snow, say!("Chłodne lata mijają. Trwały {y}.", "The cold years are over. They lasted {y}.")), Clime::Warm => (Icon::Sun, say!("Ciepłe lata mijają. Trwały {y}.", "The warm years are over. They lasted {y}.")),
                Clime::Dry => (Icon::Drought, say!("Suche lata mijają. Trwały {y}.", "The dry years are over. They lasted {y}.")), Clime::Wet => (Icon::Rain, say!("Mokre lata mijają. Trwały {y}.", "The wet years are over. They lasted {y}.")),
            }
        }
        Fact::DroughtBegan { near: n } => (Icon::Drought, { let n = near(n); say!("Susza. Najbliższa osada: {n}. Trawa żółknie, zboże usycha.", "Drought near {n}. The grass turns yellow and the grain withers.") }),
        Fact::DroughtEnded { near: n, dead, rain } => (Icon::Rain, { let n = near(n); let s = if *rain { say!("Deszcz przerywa suszę. Najbliższa osada: {n}.", "Rain breaks the drought near {n}.") } else { say!("Susza się kończy. Najbliższa osada: {n}.", "The drought near {n} is over.") }; if *dead > 0 { s + &toll(*dead) } else { s } }),
        Fact::FamineEnded { town, dead } => (Icon::Food, say!("Głód w osadzie {town} mija.", "The famine in {town} is over.") + &toll(*dead)),
        Fact::First { kind, town } => (Icon::Star, { let k = novelty(*kind); say!("Osada {town} stawia {k} na świecie.", "{town} builds {k} in the world.") }),
        Fact::FirstChild { name, town, .. } => (Icon::Heart, say!("Rodzi się pierwsze dziecko tego świata: {name}. Osada: {town}.", "The first child of this world is born in {town}: {name}.")),
        Fact::FirstHarvest { town } => (Icon::Harvest, say!("Osada {town} zbiera pierwsze plony na świecie.", "{town} brings in the first harvest in the world.")),
        Fact::Grown { town, people } => (Icon::Town, { let n = folk(*people as u64); say!("{town} jako pierwsza osada na świecie liczy {n}.", "{town} is the first town in the world to have {n}.") }),
        Fact::Crowd { people } => (Icon::People, { let n = folk(*people as u64); say!("Świat zamieszkuje już {n}.", "The world is now home to {n}.") }),
        Fact::Waned { from, to } => (Icon::Skull, { let (from, to) = (folk(*from as u64), number(*to as u64)); say!("Świat się wyludnia. Zamieszkiwało go {from}, zostało {to}.", "The world empties. It was home to {from}, now {to} are left.") }),
        Fact::WonderBegun { town, culture: c } => (Icon::Wonder, { let w = wonder(*c); say!("Osada {town} zaczyna wielkie dzieło. Powstaje {w}.", "{town} begins a great work: the {w}.") }),
        Fact::WonderDone { town, culture: c, years: y } => (Icon::Wonder, { let (w, y) = (wonder(*c), years((*y).max(1) as u64)); say!("{w}: gotowe wielkie dzieło osady {town}. Budowa trwała {y}.", "{town} completes a great work, the {w}. It took {y}.") }),
        Fact::WonderLost { town, culture: c, peril: p } => (Icon::Ruin, { let w = wonder(*c); let mut s = say!("{w} leży w gruzach. Osada: {town}.", "The {w} of {town} lies in ruins."); if let Some(p) = p { let p = peril(*p).0; s += &say!(" Przyczyna: {p}.", " Cause: {p}."); } s }),
    }
}
/// Colour of the entry in lists.
pub fn mood(f: &Fact) -> Col {
    use crate::ui::{BRASS, MOSS, RUST, SEA, VIOLET};
    match f {
        Fact::War { .. } | Fact::Battle { .. } | Fact::TownTaken { .. } | Fact::TownSacked { .. } | Fact::Raid { .. } | Fact::Revolt { .. } | Fact::Coup { .. } | Fact::AirRaid { .. } | Fact::Contact { friendly: false, .. } => RUST,
        Fact::Disaster { .. } | Fact::Havoc { .. } | Fact::Mauled { .. } | Fact::Eruption { .. } | Fact::Famine { .. } | Fact::PlagueBegan { .. } | Fact::Exodus { .. } | Fact::TownLost { .. } | Fact::StateFell { .. } | Fact::PeopleGone { .. } | Fact::Split { .. }
        | Fact::ClimeBegan { clime: Clime::Cold | Clime::Dry } | Fact::DroughtBegan { .. } | Fact::FamineEnded { .. } | Fact::Waned { .. } | Fact::WonderLost { .. } | Fact::TrainLost { .. } | Fact::AirshipLost { .. } => rgb(0xe08a4a),
        Fact::Peace { .. } | Fact::Alliance { .. } | Fact::United { .. } | Fact::PlagueEnded { .. } | Fact::TownFreed { .. } | Fact::Contact { .. } | Fact::RiverTurned { .. } | Fact::ClimeBegan { .. } | Fact::ClimeEnded { .. } | Fact::DroughtEnded { .. } => SEA,
        Fact::Arrival { .. } | Fact::Newcomers { .. } | Fact::TownFounded { .. } | Fact::TownMoved { .. } | Fact::FirstChild { .. } | Fact::FirstHarvest { .. } | Fact::Grown { .. } | Fact::Crowd { .. } => MOSS,
        Fact::Epoch { .. } | Fact::Genius { .. } | Fact::Idea { .. } | Fact::Crowned { .. } | Fact::SeatMoved { .. } | Fact::Seceded { .. } | Fact::Miracle { .. } | Fact::First { .. } | Fact::WonderBegun { .. } | Fact::WonderDone { .. } | Fact::RailOpened { .. } | Fact::AirshipFlew { .. } => BRASS,
        Fact::DarkAge { .. } | Fact::LeaderDied { .. } | Fact::Memorial { .. } | Fact::AllianceBroken { .. } => VIOLET,
    }
}
/// Filter groups of the chronicle: wars, disasters, people and realms.
pub fn shelf(f: &Fact) -> u8 {
    match f {
        Fact::War { .. } | Fact::Peace { .. } | Fact::Battle { .. } | Fact::TownTaken { .. } | Fact::TownSacked { .. } | Fact::Raid { .. } | Fact::AirRaid { .. } | Fact::Revolt { .. } | Fact::TownFreed { .. } => 0,
        Fact::Disaster { .. } | Fact::Havoc { .. } | Fact::Mauled { .. } | Fact::Eruption { .. } | Fact::Famine { .. } | Fact::PlagueBegan { .. } | Fact::PlagueEnded { .. } | Fact::Exodus { .. } | Fact::Memorial { .. } | Fact::Miracle { .. } | Fact::RiverTurned { .. }
        | Fact::ClimeBegan { .. } | Fact::ClimeEnded { .. } | Fact::DroughtBegan { .. } | Fact::DroughtEnded { .. } | Fact::FamineEnded { .. } | Fact::Waned { .. } | Fact::WonderLost { .. } | Fact::TrainLost { .. } | Fact::AirshipLost { .. } => 1,
        _ => 2,
    }
}
pub fn life(l: Life, female: bool) -> String {
    let g = |m: &'static str, f: &'static str, en: &'static str| if polish() { if female { f } else { m } } else { en }.to_string();
    match l {
        Life::Born => g("Narodziny", "Narodziny", "Born"), Life::Married => g("Ślub", "Ślub", "Married"), Life::Child => g("Narodziny dziecka", "Narodziny dziecka", "A child is born"), Life::Moved => g("Przeprowadził się", "Przeprowadziła się", "Moved to another town"), Life::Founded => g("Założył osadę", "Założyła osadę", "Founded a settlement"), Life::Crowned => g("Objął władzę", "Objęła władzę", "Took power"),
        Life::Fought => g("Walczył w bitwie", "Walczyła w bitwie", "Fought in a battle"), Life::Slew => g("Zabił wroga", "Zabiła wroga", "Slew an enemy"), Life::Widowed => g("Owdowiał", "Owdowiała", "Widowed"), Life::Genius => g("Odkrył swój talent", "Odkryła swój talent", "Discovered a rare talent"), Life::Healed => g("Cudownie ozdrowiał", "Cudownie ozdrowiała", "Miraculously healed"),
        Life::Survived(p) => { let p = peril(p).0; if polish() { format!("{}: {p}", if female { "Przeżyła" } else { "Przeżył" }) } else { format!("Survived: {p}") } }
    }
}

pub fn power_icon(p: Power) -> Icon {
    [Icon::Raise, Icon::Lower, Icon::Smooth, Icon::Spring, Icon::Halmar, Icon::Tazgar, Icon::Yrven, Icon::Skarn, Icon::Forest, Icon::Herd, Icon::Pack, Icon::Heal, Icon::Harvest, Icon::Inspire, Icon::Reconcile, Icon::Cleanse, Icon::Discord, Icon::Barren, Icon::Plague,
        Icon::Rain, Icon::Storm, Icon::Lightning, Icon::Fire, Icon::Flood, Icon::Tornado, Icon::Quake, Icon::Volcano, Icon::Meteor, Icon::Bomb, Icon::Atom, Icon::Lance, Icon::Mist, Icon::Drought][p as usize]
}
pub fn power(p: Power) -> (&'static str, &'static str) {
    match p {
        Power::Raise => (t("Podnieś ląd", "Raise land"), t("Wypiętrza teren. Z morza wyłoni się wyspa, z równiny góra.", "Lifts the ground. An island rises from the sea, a mountain from the plain.")),
        Power::Lower => (t("Obniż ląd", "Lower land"), t("Zagłębia teren. Dolina nad brzegiem wypełni się wodą.", "Sinks the ground. A valley by the shore fills with water.")),
        Power::Smooth => (t("Wygładź", "Smooth"), t("Łagodzi zbocza, żeby dało się na nich budować.", "Softens slopes so that people can build on them.")),
        Power::Spring => (t("Źródło", "Spring"), t("Tryska rzeka i sama szuka drogi do morza.", "A river springs up and finds its own way to the sea.")),
        Power::Halmar | Power::Tazgar | Power::Yrven | Power::Skarn => { let c = Culture::from_u8(p as u8 - Power::Halmar as u8); (culture(c), culture_line(c)) }
        Power::Forest => (t("Las", "Forest"), t("Sadzi drzewa odpowiednie dla klimatu.", "Plants trees that suit the climate.")),
        Power::Herd => (t("Stado", "Herd"), t("Jelenie, bizony, kozy albo dziki, zależnie od krainy.", "Deer, bison, goats or boars, depending on the land.")),
        Power::Pack => (t("Drapieżniki", "Predators"), t("Wilki, a w lasach i górach także niedźwiedzie. Pilnują, by stad nie było za dużo.", "Wolves, and bears in forests and mountains. They keep the herds in check.")),
        Power::Heal => (t("Uzdrowienie", "Healing"), t("Leczy choroby, rany i skażenie. Daje odporność na 12 lat.", "Cures illness, wounds and radiation. Gives immunity for 12 years.")),
        Power::Harvest => (t("Urodzaj", "Bounty"), t("Pola dojrzewają od razu i dają więcej przez 4 lata.", "Fields ripen at once and yield more for 4 years.")),
        Power::Inspire => (t("Natchnienie", "Inspiration"), t("Osada uczy się szybciej przez 9 lat, a ktoś odkrywa w sobie talent.", "The town learns faster for 9 years and someone discovers a rare talent.")),
        Power::Reconcile => (t("Pojednanie", "Reconciliation"), t("Kończy wojny, uspokaja bunty i osłabia dawne urazy.", "Ends wars, calms revolts and softens old grudges.")),
        Power::Cleanse => (t("Oczyszczenie", "Cleansing"), t("Usuwa skażenie, gaz, wodę powodziową i ogień.", "Removes radiation, gas, flood water and fire.")),
        Power::Discord => (t("Niezgoda", "Discord"), t("Sieje niepokój i urazy między sąsiadami. Państwo może pęknąć.", "Sows unrest and grudges between neighbours. A state may break.")),
        Power::Barren => (t("Jałowa ziemia", "Barren soil"), t("Wysysa z gleby życie. Pola przestają rodzić.", "Drains the life from the soil. Fields stop bearing.")),
        Power::Plague => (t("Zaraza", "Plague"), t("Przenosi się z człowieka na człowieka, także z kupcami.", "Passes from person to person, and travels with traders.")),
        Power::Drought => (t("Susza", "Drought"), t("Chmury omijają okolicę, trawa żółknie, zboże usycha. Przerwie ją zesłany deszcz.", "Clouds stay away, grass turns to straw and grain withers. Rain that you send breaks it.")),
        Power::Rain => (t("Deszcz", "Rain"), t("Nawadnia pola i gasi ogień. W mrozie pada śnieg.", "Waters the fields and puts out fires. Falls as snow in the cold.")),
        Power::Storm => (t("Burza", "Storm"), t("Ulewa, wiatr i pioruny, które potrafią podpalić las.", "Downpour, wind and lightning that can set a forest alight.")),
        Power::Lightning => (t("Piorun", "Lightning"), t("Jedno uderzenie dokładnie we wskazane miejsce.", "One strike, exactly where you point.")),
        Power::Fire => (t("Ogień", "Fire"), t("Rozprzestrzenia się z wiatrem po trawie, lesie i dachach.", "Spreads with the wind over grass, woods and roofs.")),
        Power::Flood => (t("Powódź", "Flood"), t("Woda spływa w dół, zalewa domy i niszczy plony.", "Water runs downhill, drowns houses and ruins the crops.")),
        Power::Tornado => (t("Tornado", "Tornado"), t("Zrywa dachy i porywa ludzi.", "Tears off roofs and carries people away.")),
        Power::Quake => (t("Trzęsienie ziemi", "Earthquake"), t("Pęka ziemia, walą się domy. Pod wodą budzi falę.", "The ground splits and houses fall. Under the sea it wakes a wave.")),
        Power::Volcano => (t("Wulkan", "Volcano"), t("Wyrasta góra, płynie lawa, popiół przesłania niebo. Po latach zostaje żyzna ziemia.", "A mountain grows, lava flows, ash darkens the sky. Years later the soil is rich.")),
        Power::Meteor => (t("Meteoryt", "Meteorite"), t("Krater, pożary i gwiezdny metal. W morzu wywoła falę.", "A crater, fires and star metal. In the sea it raises a wave.")),
        Power::Bomb => (t("Bomba", "Bomb"), t("Fala uderzeniowa burzy domy i zostawia krater.", "The shock wave levels houses and leaves a crater.")),
        Power::Atom => (t("Bomba atomowa", "Atomic bomb"), t("Błysk, fala, pożary, opad. Skażenie na dziesiątki lat, ucieczka ocalałych, trwoga na całym świecie.", "Flash, shock wave, fires, fallout. Radiation for decades, survivors in flight, dread across the world.")),
        Power::Lance => (t("Słoneczna lanca", "Sun lance"), t("Promień topi ziemię na szkło.", "A beam that melts the ground to glass.")),
        Power::Mist => (t("Czarna mgła", "Black mist"), t("Ciężki gaz spływa w doliny i płynie z wiatrem.", "Heavy gas sinks into valleys and drifts with the wind.")),
    }
}
pub fn group(g: Group) -> (&'static str, Icon, Col) {
    match g { Group::Land => (t("Ziemia", "Land"), Icon::Land, rgb(0xc9a35b)), Group::Life => (t("Życie", "Life"), Icon::Life, rgb(0x93b67c)), Group::Favour => (t("Łaski", "Favours"), Icon::Favour, rgb(0xecd49a)), Group::Curse => (t("Klątwy", "Curses"), Icon::Curse, rgb(0xa48bc4)), Group::Element => (t("Żywioły", "Elements"), Icon::Element, rgb(0x74a9c2)), Group::Weapon => (t("Broń", "Weapons"), Icon::Weapon, rgb(0xd9694a)) }
}
pub const GROUPS: [Group; 6] = [Group::Land, Group::Life, Group::Favour, Group::Curse, Group::Element, Group::Weapon];
pub fn refusal(p: Power, r: Refusal) -> String {
    let n = power(p).0;
    let why = match r { Refusal::Water => t("tu jest woda", "there is water here"), Refusal::NeedsLand => t("potrzebny jest suchy ląd", "it needs dry land"), Refusal::Crowded => t("za blisko czegoś, co już tu jest", "too close to something already here"), Refusal::Nobody => t("nikogo tu nie ma", "there is nobody here"), Refusal::NoWay => t("tu się nie da", "it cannot be done here"), Refusal::Enough => t("świat nie zniesie więcej", "the world cannot bear any more"),
        Refusal::Rain => t("w deszczu zaraz gaśnie", "it soon goes out in the rain"), Refusal::Snow => t("na mrozie i śniegu zaraz gaśnie", "it soon goes out in frost and snow"), Refusal::Bare => t("nie ma się tu co palić", "there is nothing here to burn") };
    format!("{n}: {why}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn polish_numbers() {
        set_lang(Lang::Pl);
        for (n, w) in [(1, "1 rok"), (2, "2 lata"), (5, "5 lat"), (12, "12 lat"), (22, "22 lata"), (112, "112 lat"), (21, "21 lat"), (12345, "12\u{a0}345 lat")] { assert_eq!(years(n), w); }
    }
}
