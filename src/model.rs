use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::fmt;
use strum::{Display, EnumString};

// ─── Task 2: Enums ───

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Display, EnumString)]
#[strum(serialize_all = "snake_case")]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum Site {
    #[serde(rename = "linkedin")]
    #[strum(serialize = "linkedin")]
    LinkedIn,
    #[default]
    Indeed,
    #[serde(rename = "zip_recruiter")]
    ZipRecruiter,
    Glassdoor,
    Google,
    Bayt,
    Naukri,
    #[serde(rename = "bd_jobs")]
    #[strum(serialize = "bd_jobs")]
    BDJobs,
}


#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Display, EnumString)]
#[strum(serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum JobType {
    #[strum(serialize = "fulltime")]
    FullTime,
    #[strum(serialize = "parttime")]
    PartTime,
    Contract,
    Temporary,
    Internship,
    #[strum(serialize = "perdiem")]
    PerDiem,
    Nights,
    Other,
    Summer,
    Volunteer,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Display, EnumString)]
#[strum(serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum CompensationInterval {
    Yearly,
    Monthly,
    Weekly,
    Daily,
    Hourly,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Display, EnumString)]
#[strum(serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum DescriptionFormat {
    #[default]
    Markdown,
    Html,
    Plain,
}


#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Display, EnumString)]
#[strum(serialize_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum SalarySource {
    DirectData,
    Description,
}

// ─── Task 3: Country Enum ───

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, EnumString)]
#[strum(serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum Country {
    #[strum(serialize = "usa", serialize = "us", serialize = "united states")]
    USA,
    #[strum(serialize = "uk", serialize = "united kingdom")]
    UK,
    #[strum(serialize = "canada", serialize = "ca")]
    Canada,
    #[strum(serialize = "australia", serialize = "au")]
    Australia,
    #[strum(serialize = "india", serialize = "in")]
    India,
    #[strum(serialize = "germany", serialize = "de")]
    Germany,
    #[strum(serialize = "france", serialize = "fr")]
    France,
    #[strum(serialize = "brazil", serialize = "br")]
    Brazil,
    #[strum(serialize = "mexico", serialize = "mx")]
    Mexico,
    #[strum(serialize = "japan", serialize = "jp")]
    Japan,
    #[strum(serialize = "singapore", serialize = "sg")]
    Singapore,
    #[strum(serialize = "china", serialize = "cn")]
    China,
    #[strum(serialize = "south korea", serialize = "kr")]
    SouthKorea,
    #[strum(serialize = "italy", serialize = "it")]
    Italy,
    #[strum(serialize = "spain", serialize = "es")]
    Spain,
    #[strum(serialize = "netherlands", serialize = "nl")]
    Netherlands,
    #[strum(serialize = "sweden", serialize = "se")]
    Sweden,
    #[strum(serialize = "switzerland", serialize = "ch")]
    Switzerland,
    #[strum(serialize = "norway", serialize = "no")]
    Norway,
    #[strum(serialize = "denmark", serialize = "dk")]
    Denmark,
    #[strum(serialize = "finland", serialize = "fi")]
    Finland,
    #[strum(serialize = "austria", serialize = "at")]
    Austria,
    #[strum(serialize = "belgium", serialize = "be")]
    Belgium,
    #[strum(serialize = "ireland", serialize = "ie")]
    Ireland,
    #[strum(serialize = "portugal", serialize = "pt")]
    Portugal,
    #[strum(serialize = "poland", serialize = "pl")]
    Poland,
    #[strum(serialize = "czech republic", serialize = "cz")]
    CzechRepublic,
    #[strum(serialize = "romania", serialize = "ro")]
    Romania,
    #[strum(serialize = "hungary", serialize = "hu")]
    Hungary,
    #[strum(serialize = "greece", serialize = "gr")]
    Greece,
    #[strum(serialize = "turkey", serialize = "tr")]
    Turkey,
    #[strum(serialize = "russia", serialize = "ru")]
    Russia,
    #[strum(serialize = "ukraine", serialize = "ua")]
    Ukraine,
    #[strum(serialize = "israel", serialize = "il")]
    Israel,
    #[strum(serialize = "united arab emirates", serialize = "uae", serialize = "ae")]
    UAE,
    #[strum(serialize = "saudi arabia", serialize = "sa")]
    SaudiArabia,
    #[strum(serialize = "qatar", serialize = "qa")]
    Qatar,
    #[strum(serialize = "kuwait", serialize = "kw")]
    Kuwait,
    #[strum(serialize = "bahrain", serialize = "bh")]
    Bahrain,
    #[strum(serialize = "oman", serialize = "om")]
    Oman,
    #[strum(serialize = "egypt", serialize = "eg")]
    Egypt,
    #[strum(serialize = "south africa", serialize = "za")]
    SouthAfrica,
    #[strum(serialize = "nigeria", serialize = "ng")]
    Nigeria,
    #[strum(serialize = "kenya", serialize = "ke")]
    Kenya,
    #[strum(serialize = "morocco", serialize = "ma")]
    Morocco,
    #[strum(serialize = "argentina", serialize = "ar")]
    Argentina,
    #[strum(serialize = "chile", serialize = "cl")]
    Chile,
    #[strum(serialize = "colombia", serialize = "co")]
    Colombia,
    #[strum(serialize = "peru", serialize = "pe")]
    Peru,
    #[strum(serialize = "venezuela", serialize = "ve")]
    Venezuela,
    #[strum(serialize = "new zealand", serialize = "nz")]
    NewZealand,
    #[strum(serialize = "indonesia", serialize = "id")]
    Indonesia,
    #[strum(serialize = "malaysia", serialize = "my")]
    Malaysia,
    #[strum(serialize = "philippines", serialize = "ph")]
    Philippines,
    #[strum(serialize = "thailand", serialize = "th")]
    Thailand,
    #[strum(serialize = "vietnam", serialize = "vn")]
    Vietnam,
    #[strum(serialize = "taiwan", serialize = "tw")]
    Taiwan,
    #[strum(serialize = "hong kong", serialize = "hk")]
    HongKong,
    #[strum(serialize = "pakistan", serialize = "pk")]
    Pakistan,
    #[strum(serialize = "bangladesh", serialize = "bd")]
    Bangladesh,
    #[strum(serialize = "sri lanka", serialize = "lk")]
    SriLanka,
    #[strum(serialize = "nepal", serialize = "np")]
    Nepal,
    #[strum(serialize = "jordan", serialize = "jo")]
    Jordan,
    #[strum(serialize = "lebanon", serialize = "lb")]
    Lebanon,
    #[strum(serialize = "iraq", serialize = "iq")]
    Iraq,
    #[strum(serialize = "ghana", serialize = "gh")]
    Ghana,
    #[strum(serialize = "tanzania", serialize = "tz")]
    Tanzania,
    #[strum(serialize = "ethiopia", serialize = "et")]
    Ethiopia,
}

impl fmt::Display for Country {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Country::USA => write!(f, "USA"),
            Country::UK => write!(f, "UK"),
            Country::UAE => write!(f, "UAE"),
            Country::SouthKorea => write!(f, "South Korea"),
            Country::SouthAfrica => write!(f, "South Africa"),
            Country::NewZealand => write!(f, "New Zealand"),
            Country::CzechRepublic => write!(f, "Czech Republic"),
            Country::SaudiArabia => write!(f, "Saudi Arabia"),
            Country::HongKong => write!(f, "Hong Kong"),
            Country::SriLanka => write!(f, "Sri Lanka"),
            _ => write!(f, "{:?}", self),
        }
    }
}

impl Country {
    pub fn indeed_domain(&self) -> &'static str {
        match self {
            Country::USA => "com",
            Country::UK => "co.uk",
            Country::Canada => "ca",
            Country::Australia => "com.au",
            Country::India => "co.in",
            Country::Germany => "de",
            Country::France => "fr",
            Country::Brazil => "com.br",
            Country::Mexico => "com.mx",
            Country::Japan => "jp",
            Country::Singapore => "sg",
            Country::China => "cn",
            Country::SouthKorea => "kr",
            Country::Italy => "it",
            Country::Spain => "es",
            Country::Netherlands => "nl",
            Country::Sweden => "se",
            Country::Switzerland => "ch",
            Country::Norway => "no",
            Country::Denmark => "dk",
            Country::Finland => "fi",
            Country::Austria => "at",
            Country::Belgium => "be",
            Country::Ireland => "ie",
            Country::Portugal => "pt",
            Country::Poland => "pl",
            Country::CzechRepublic => "cz",
            Country::Romania => "ro",
            Country::Hungary => "hu",
            Country::Greece => "gr",
            Country::Turkey => "com.tr",
            Country::Russia => "ru",
            Country::Ukraine => "ua",
            Country::Israel => "il",
            Country::UAE => "ae",
            Country::SaudiArabia => "sa",
            Country::Qatar => "qa",
            Country::Kuwait => "kw",
            Country::Bahrain => "bh",
            Country::Oman => "om",
            Country::Egypt => "eg",
            Country::SouthAfrica => "co.za",
            Country::Nigeria => "ng",
            Country::Kenya => "ke",
            Country::Morocco => "ma",
            Country::Argentina => "com.ar",
            Country::Chile => "cl",
            Country::Colombia => "com.co",
            Country::Peru => "pe",
            Country::Venezuela => "co.ve",
            Country::NewZealand => "co.nz",
            Country::Indonesia => "co.id",
            Country::Malaysia => "com.my",
            Country::Philippines => "com.ph",
            Country::Thailand => "co.th",
            Country::Vietnam => "vn",
            Country::Taiwan => "tw",
            Country::HongKong => "hk",
            Country::Pakistan => "com.pk",
            Country::Bangladesh => "com.bd",
            Country::SriLanka => "lk",
            Country::Nepal => "np",
            Country::Jordan => "jo",
            Country::Lebanon => "lb",
            Country::Iraq => "iq",
            Country::Ghana => "gh",
            Country::Tanzania => "tz",
            Country::Ethiopia => "et",
        }
    }

    pub fn glassdoor_domain(&self) -> &'static str {
        match self {
            Country::USA => "www.glassdoor.com",
            Country::UK => "www.glassdoor.co.uk",
            Country::Canada => "www.glassdoor.ca",
            Country::Australia => "www.glassdoor.com.au",
            Country::India => "www.glassdoor.co.in",
            Country::Brazil => "www.glassdoor.com.br",
            Country::Mexico => "www.glassdoor.com.mx",
            Country::Singapore => "www.glassdoor.sg",
            Country::Argentina => "www.glassdoor.com.ar",
            Country::HongKong => "www.glassdoor.com.hk",
            Country::NewZealand => "www.glassdoor.co.nz",
            _ => "www.glassdoor.com",
        }
    }
}

// ─── Task 4: Structs ───

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Location {
    pub city: Option<String>,
    pub state: Option<String>,
    pub country: Option<Country>,
}

impl Location {
    pub fn display_location(&self) -> String {
        let parts: Vec<String> = [
            self.city.clone(),
            self.state.clone(),
            self.country.as_ref().map(|c| c.to_string()),
        ]
        .into_iter()
        .flatten()
        .collect();
        parts.join(", ")
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Compensation {
    pub interval: Option<CompensationInterval>,
    pub min_amount: Option<f64>,
    pub max_amount: Option<f64>,
    pub currency: Option<String>,
}

impl Compensation {
    pub fn currency_or_default(&self) -> &str {
        self.currency.as_deref().unwrap_or("USD")
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JobPost {
    pub id: Option<String>,
    pub site: Site,
    pub job_url: Option<String>,
    pub job_url_direct: Option<String>,
    pub title: Option<String>,
    pub company_name: Option<String>,
    pub company_url: Option<String>,
    pub location: Option<Location>,
    pub description: Option<String>,
    pub company_industry: Option<String>,
    pub company_addresses: Option<Vec<String>>,
    pub company_num_employees: Option<String>,
    pub company_revenue: Option<String>,
    pub company_description: Option<String>,
    pub company_logo: Option<String>,
    pub banner_photo_url: Option<String>,
    pub job_type: Vec<JobType>,
    pub compensation: Option<Compensation>,
    pub date_posted: Option<NaiveDate>,
    pub emails: Vec<String>,
    pub is_remote: bool,
    pub listing_type: Option<String>,
    pub job_level: Option<String>,
    pub job_function: Option<String>,
    pub skills: Option<Vec<String>>,
    pub experience_range: Option<String>,
    pub company_rating: Option<f64>,
    pub company_reviews_count: Option<u64>,
    pub vacancy_count: Option<u32>,
    pub work_from_home_type: Option<String>,
}
