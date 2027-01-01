//! Topic prompts for HR, separate from numeric findings and their source decisions.
use complyph_extract::{Location, Report};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HrPrompt {
    pub title: String,
    pub authority: String,
    pub question: String,
    pub location: Location,
    pub passage: String,
}

struct Topic {
    trigger: Regex,
    title: &'static str,
    authority: &'static str,
    question: &'static str,
}

static TOPICS: LazyLock<Vec<Topic>> = LazyLock::new(|| {
    [
        (r"minimum (?:daily )?wage|daily (?:basic )?(?:wage|rate)|wage order",
        "Regional wage coverage", "Labor Code Art. 99 and applicable RTWPB wage order",
        "Which worksite, region, industry, establishment size, wage category, exemption and effective tranche apply? Check the dated regional order before comparing amounts."),
        (r"(?:salary|payroll|wage) deductions?|deduct(?:ed|ions?)? from (?:your |the )?(?:salary|wages|pay)|cash bond",
        "Deductions and deposits", "Labor Code Arts. 113–116",
        "What authorizes this deduction or deposit? Check the purpose, limits, required process and any written authorization. Consent alone may not settle the issue."),
        (r"(?:13th|thirteenth)[- ]month (?:pay|benefit)",
        "13th-month benefit", "P.D. 851, Memorandum Order 28 (1986) and revised guidelines",
        "Check employee coverage, qualifying service, basic salary components, proportional entitlement and payment dates. Review the tax exclusion separately."),
        (r"paternity leave",
        "Paternity leave", "R.A. 8187 Secs. 2–3 and R.A. 11210 Sec. 6",
        "Verify the qualifying delivery, relationship, cohabitation, notice and leave terms. Keep paternity leave separate from any allocated maternity credits."),
        (r"solo[- ]parent(?:s|'s|’s)? (?:parental )?leave|parental leave (?:for|of) solo parents?",
        "Solo-parent leave", "R.A. 8972 Sec. 8 as amended by R.A. 11861",
        "Check current eligibility documents, service period, working days, pay and annual use. Distinguish this from additional maternity leave."),
        (r"special leave (?:benefit )?for women|gynecological (?:surgery|disorder)",
        "Special leave for women", "R.A. 9710 Sec. 18",
        "Verify qualifying service, surgery, recovery period and pay using confidential records. Avoid including medical details in review notes."),
        (r"project[- ]based|fixed[- ]term|casual (?:worker|employee|employment)|seasonal employment|independent contractor",
        "Employment classification", "Labor Code Arts. 294–295 and applicable jurisprudence",
        "What work is actually performed and who controls it? Verify project scope, duration, recurring work, service history and any special regime independently of the label."),
        (r"regulari[sz]ation|probationary standards|standards for (?:regular|permanent) employment",
        "Regularization", "Labor Code Art. 296",
        "Which reasonable standards were communicated at engagement? Check when work started, any applicable exception and whether work continued after probation."),
        (r"notice to explain|show[- ]cause (?:notice|order)|dismissal|termination (?:for|due to|of employment)|just cause",
        "Termination procedure", "Labor Code Arts. 292(b), 297–299 and DOLE D.O. 147-15",
        "Identify the ground first. Check the required notices, evidence, opportunity to respond, recipients and dates for that ground. Do not assume one process fits all grounds."),
        (r"separation (?:pay|benefits?)|retrenchment|redundancy|closure of (?:the )?(?:business|establishment)",
        "Separation pay assessment", "Labor Code Arts. 298–299",
        "Confirm the specific ground and supporting facts. Check the proper salary basis, service rounding, applicable minimum, per-year amount and any more favourable terms."),
        (r"sexual harassment|gender[- ]based (?:sexual )?harassment|safe spaces act|committee on decorum",
        "Harassment and Safe Spaces", "R.A. 7877 Sec. 4 and R.A. 11313 Secs. 16–19",
        "Check coverage of workplace and online conduct, prevention measures, reporting routes, independent investigation, confidentiality, protection from retaliation and policy distribution."),
        (r"sex discrimination|gender discrimination|equal (?:pay|remuneration)|on (?:the )?basis of (?:sex|gender)|pregnancy discrimination",
        "Equal treatment", "Labor Code Art. 133 (formerly 135) and R.A. 11210 Sec. 16",
        "Review comparable work, compensation, employment decisions, promotion criteria and treatment of pregnancy or leave. Identify the facts and applicable protection."),
        (r"privacy notice|data privacy|(?:collect|process|share|consent to).{0,60}personal (?:information|data)",
        "Employee information", "R.A. 10173 Secs. 11–13, 16 and 20",
        "For each purpose, check transparency, necessity, the applicable lawful basis, recipients, safeguards and data subject rights. Assess sensitive information separately."),
        (r"data retention|retention (?:period|schedule)|retain(?:ed|ing)? .{0,48}(?:employee records|personal data|personnel files)",
        "Records retention", "R.A. 10173 Sec. 11 and applicable records requirements",
        "What purpose or legal requirement supports the period? Verify deletion, secure disposal, access controls and justified holds. There is no single period assumed here."),
        (r"OSH (?:program|committee|policy)|safety (?:and health )?(?:officer|committee|program|policy)|hazard (?:assessment|reporting)|occupational safety",
        "Workplace safety arrangements", "R.A. 11058 Secs. 9–15 and DOLE D.O. 252-25",
        "Verify the worksite risk classification, headcount, controls, safety program, committee, officer qualifications and required facilities under current rules."),
        (r"(?:SSS|Pag[- ]IBIG|PhilHealth) (?:remittance|deductions?|contributions?)|remit(?:tance)? .{0,32}(?:SSS|Pag[- ]IBIG|PhilHealth)",
        "Contribution and remittance records", "R.A. 11199, R.A. 9679, R.A. 11223 and current agency issuances",
        "Confirm membership, period, salary base, applicable caps, shares and agency deadlines. Reconcile proof of remittance and posting. Check the 2027 PhilHealth schedule manually."),
    ].into_iter().map(|(pattern,title,authority,question)| Topic {
        trigger:Regex::new(&format!(r"(?i)\b(?:{pattern})\b")).expect("compiled HR topic"),
        title,authority,question
    }).collect()
});

pub(crate) fn prompts(report: &Report) -> Vec<HrPrompt> {
    // One bounded example per topic, even when several pages repeat a clause.
    TOPICS
        .iter()
        .filter_map(|topic| {
            report.units.iter().find_map(|unit| {
                let hit = topic.trigger.find(&unit.text)?;
                let passage = hit.as_str().to_owned();
                Some(HrPrompt {
                    title: topic.title.into(),
                    authority: topic.authority.into(),
                    question: topic.question.into(),
                    location: unit.location.clone(),
                    passage,
                })
            })
        })
        .collect()
}
