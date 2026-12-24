use std::collections::HashMap;

use crate::core::audit::{duplicate_ci_findings, AuditFixKind, AuditItem, Severity};
use crate::core::auth::{hash_secret, Role, UserAccount};
use crate::core::model::{MonthSnapshot, WorkerRecord};

pub const TEST_ACTIVE_PERIOD: &str = "2026-02";
pub const TEST_PREV_PERIOD: &str = "2026-01";
pub const TEST_OLDER_PERIOD: &str = "2025-12";
pub const TEST_PREV_MONTH: &str = "Enero 2026";
pub const TEST_OLDER_MONTH: &str = "Diciembre 2025";

pub fn demo_users() -> Vec<UserAccount> {
    let admin_hash = hash_secret("Admin123!").expect("hash admin test");
    let reader_hash = hash_secret("Lectura123!").expect("hash reader test");
    let recovery_hash = hash_secret("TESTRECOVERY1234").expect("hash recovery test");
    vec![
        UserAccount {
            username: "admin".to_string(),
            display_name: "Administrador".to_string(),
            password_hash: admin_hash,
            recovery_hash,
            must_change_password: false,
            role: Role::Admin,
            can_export: true,
            active: true,
        },
        UserAccount {
            username: "consulta".to_string(),
            display_name: "Usuario Consulta".to_string(),
            password_hash: reader_hash,
            recovery_hash: String::new(),
            must_change_password: false,
            role: Role::Reader,
            can_export: false,
            active: true,
        },
    ]
}

#[allow(clippy::too_many_lines)]
pub fn demo_workers() -> Vec<WorkerRecord> {
    struct Seed<'a> {
        plaza: &'a str,
        name: &'a str,
        ci: &'a str,
        cargo: &'a str,
        estamento: &'a str,
        category: &'a str,
        group: &'a str,
        vinculo: &'a str,
        sex: &'static str,
        age: &'static str,
        basic: i64,
        sen: i64,
        night: i64,
        other: i64,
        in_mission: bool,
        reported: Option<i64>,
    }

    let seeds: [Seed<'_>; 44] = [
        Seed {
            plaza: "AD-001",
            name: "Lic. Fernando Reyes Castro",
            ci: "79060211245",
            cargo: "Especialista en Economía",
            estamento: "Administrativos",
            category: "A",
            group: "XIII",
            vinculo: "Plantilla",
            sex: "M",
            age: "45–59",
            basic: 344_000,
            sen: 57_000,
            night: 42_000,
            other: 33_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "AD-002",
            name: "Sonia Beatriz Ponce Lara",
            ci: "86101929132",
            cargo: "Técnica de Recursos Humanos",
            estamento: "Administrativos",
            category: "A",
            group: "IX",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 269_000,
            sen: 44_000,
            night: 33_000,
            other: 25_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "AD-003",
            name: "Lorena Valdés Herrera",
            ci: "92011618778",
            cargo: "Cajera Pagadora",
            estamento: "Administrativos",
            category: "A",
            group: "VII",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 236_000,
            sen: 39_000,
            night: 29_000,
            other: 22_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "AD-004",
            name: "Esteban Cabrera Torres",
            ci: "79060211245",
            cargo: "Asistente de Archivo y Mesa",
            estamento: "Administrativos",
            category: "A",
            group: "V",
            vinculo: "Pluriempleo",
            sex: "M",
            age: "45–59",
            basic: 211_000,
            sen: 34_000,
            night: 26_000,
            other: 20_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "C-001",
            name: "Dra. Beatriz Morales Vega",
            ci: "74051214318",
            cargo: "Directora General",
            estamento: "Cuadros",
            category: "C",
            group: "XXV",
            vinculo: "Plantilla",
            sex: "F",
            age: "45–59",
            basic: 690_000,
            sen: 114_000,
            night: 86_000,
            other: 66_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "C-002",
            name: "Dr. Héctor Salgado Ruiz",
            ci: "71082422124",
            cargo: "Subdirector de Asistencia Médica",
            estamento: "Cuadros",
            category: "C",
            group: "XXIII",
            vinculo: "Plantilla",
            sex: "M",
            age: "45–59",
            basic: 603_000,
            sen: 100_000,
            night: 75_000,
            other: 58_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "C-003",
            name: "Lic. Martha Domínguez Cruz",
            ci: "79031510839",
            cargo: "Jefa de Enfermería",
            estamento: "Cuadros",
            category: "C",
            group: "XIX",
            vinculo: "Plantilla",
            sex: "F",
            age: "45–59",
            basic: 517_000,
            sen: 85_000,
            night: 64_000,
            other: 50_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "E-001",
            name: "Dra. Claudia Benítez Flores",
            ci: "87081218332",
            cargo: "Estomatóloga General Integral",
            estamento: "Estomatólogos",
            category: "T",
            group: "XX",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 431_000,
            sen: 71_000,
            night: 53_000,
            other: 41_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "E-002",
            name: "Dr. Nicolás Vargas Peña",
            ci: "83010924546",
            cargo: "Especialista en Ortodoncia",
            estamento: "Estomatólogos",
            category: "T",
            group: "XXI",
            vinculo: "Plantilla",
            sex: "M",
            age: "30–44",
            basic: 514_000,
            sen: 85_000,
            night: 63_000,
            other: 49_000,
            in_mission: true,
            reported: None,
        },
        Seed {
            plaza: "E-003",
            name: "Dra. Daniela Miranda Silva",
            ci: "93052719054",
            cargo: "Especialista en Prótesis Dental",
            estamento: "Estomatólogos",
            category: "T",
            group: "XXI",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 466_000,
            sen: 77_000,
            night: 58_000,
            other: 45_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ES-001",
            name: "Lic. Lucía Serrano Blanco",
            ci: "88022416571",
            cargo: "Lic. Enfermería Intensivista",
            estamento: "Enfermería Superior",
            category: "T",
            group: "XVIII",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 503_000,
            sen: 83_000,
            night: 62_000,
            other: 48_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ES-002",
            name: "Lic. Patricia Campos León",
            ci: "90091322493",
            cargo: "Lic. Enfermería Quirúrgica",
            estamento: "Enfermería Superior",
            category: "T",
            group: "XVII",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 449_000,
            sen: 74_000,
            night: 55_000,
            other: 43_000,
            in_mission: false,
            reported: Some(0),
        },
        Seed {
            plaza: "ES-003",
            name: "Lic. Andrés Lozano Gil",
            ci: "85041133280",
            cargo: "Lic. Enfermería Pediátrica",
            estamento: "Enfermería Superior",
            category: "T",
            group: "XVII",
            vinculo: "Plantilla",
            sex: "M",
            age: "30–44",
            basic: 451_000,
            sen: 75_000,
            night: 56_000,
            other: 43_000,
            in_mission: true,
            reported: None,
        },
        Seed {
            plaza: "ES-004",
            name: "Lic. Carmen Bravo Vela",
            ci: "76052521975",
            cargo: "Supervisora de Sala",
            estamento: "Enfermería Superior",
            category: "T",
            group: "XVI",
            vinculo: "Plantilla",
            sex: "F",
            age: "45–59",
            basic: 432_000,
            sen: 72_000,
            night: 54_000,
            other: 42_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ES-005",
            name: "Lic. Tomás Guerrero Mar",
            ci: "94031965448",
            cargo: "Lic. Enfermería Clínica",
            estamento: "Enfermería Superior",
            category: "T",
            group: "XV",
            vinculo: "Plantilla",
            sex: "M",
            age: "30–44",
            basic: 415_000,
            sen: 69_000,
            night: 51_000,
            other: 40_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ES-006",
            name: "Lic. Lucía Serrano Blanco",
            ci: "88022416571",
            cargo: "Coord. Turno Nocturno",
            estamento: "Enfermería Superior",
            category: "T",
            group: "XV",
            vinculo: "Pluriempleo",
            sex: "F",
            age: "30–44",
            basic: 397_000,
            sen: 66_000,
            night: 49_000,
            other: 38_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ET-001",
            name: "Téc. Sofía Reyes Pardo",
            ci: "87021534559",
            cargo: "Enfermera Técnica A",
            estamento: "Enfermería Técnica",
            category: "T",
            group: "XIV",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 354_000,
            sen: 58_000,
            night: 44_000,
            other: 34_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ET-002",
            name: "Téc. David Vargas Cano",
            ci: "99031876542",
            cargo: "Enfermero de Guardia",
            estamento: "Enfermería Técnica",
            category: "T",
            group: "XIII",
            vinculo: "Plantilla",
            sex: "M",
            age: "<30",
            basic: 337_000,
            sen: 55_000,
            night: 41_000,
            other: 32_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ET-003",
            name: "Téc. Natalia Iglesias Mora",
            ci: "3041234517",
            cargo: "Enfermera Vacunatorio",
            estamento: "Enfermería Técnica",
            category: "T",
            group: "XII",
            vinculo: "Plantilla",
            sex: "F",
            age: "<30",
            basic: 319_000,
            sen: 52_000,
            night: 39_000,
            other: 30_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ET-004",
            name: "Téc. Raúl Medina Flores",
            ci: "96091219860",
            cargo: "Enfermero Consulta Externa",
            estamento: "Enfermería Técnica",
            category: "T",
            group: "XI",
            vinculo: "Plantilla",
            sex: "M",
            age: "<30",
            basic: 304_000,
            sen: 50_000,
            night: 37_000,
            other: 29_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "ET-005",
            name: "Téc. Valeria Ortiz Paz",
            ci: "98070998753",
            cargo: "Enfermera Polivalente",
            estamento: "Enfermería Técnica",
            category: "T",
            group: "X",
            vinculo: "Plantilla",
            sex: "F",
            age: "<30",
            basic: 288_000,
            sen: 48_000,
            night: 36_000,
            other: 28_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "M-001",
            name: "Dr. Jorge Herrera Cruz",
            ci: "74090855662",
            cargo: "Cirujano General",
            estamento: "Médicos",
            category: "T",
            group: "XXIV",
            vinculo: "Plantilla",
            sex: "M",
            age: "45–59",
            basic: 661_000,
            sen: 109_000,
            night: 82_000,
            other: 64_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "M-002",
            name: "Dra. Camila Herrera León",
            ci: "81051412355",
            cargo: "Médico Intensivista",
            estamento: "Médicos",
            category: "T",
            group: "XXIII",
            vinculo: "Plantilla",
            sex: "F",
            age: "45–59",
            basic: 600_000,
            sen: 99_000,
            night: 74_000,
            other: 58_000,
            in_mission: false,
            reported: Some(796_000),
        },
        Seed {
            plaza: "M-003",
            name: "Dr. Carlos Pérez Díaz",
            ci: "86051412340",
            cargo: "Especialista Medicina Interna",
            estamento: "Médicos",
            category: "T",
            group: "XXII",
            vinculo: "Plantilla",
            sex: "M",
            age: "30–44",
            basic: 596_000,
            sen: 99_000,
            night: 74_000,
            other: 57_000,
            in_mission: true,
            reported: None,
        },
        Seed {
            plaza: "M-004",
            name: "Dra. Laura Núñez Soto",
            ci: "89072133451",
            cargo: "Especialista Pediatría",
            estamento: "Médicos",
            category: "T",
            group: "XXI",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 570_000,
            sen: 94_000,
            night: 71_000,
            other: 55_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "M-005",
            name: "Dra. Rosa Jiménez Blanco",
            ci: "62021977899",
            cargo: "Especialista Geriatría",
            estamento: "Médicos",
            category: "T",
            group: "XXII",
            vinculo: "Plantilla",
            sex: "F",
            age: "60+",
            basic: 585_000,
            sen: 97_000,
            night: 72_000,
            other: 56_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "M-006",
            name: "Dr. Miguel Torres Lara",
            ci: "85082711226",
            cargo: "Especialista Ortopedia",
            estamento: "Médicos",
            category: "T",
            group: "XXI",
            vinculo: "Plantilla",
            sex: "M",
            age: "30–44",
            basic: 556_000,
            sen: 92_000,
            night: 69_000,
            other: 53_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "M-007",
            name: "Dra. Isabel Campos Mora",
            ci: "63060743219",
            cargo: "Especialista Cardiología",
            estamento: "Médicos",
            category: "T",
            group: "XXIII",
            vinculo: "Plantilla",
            sex: "F",
            age: "60+",
            basic: 618_000,
            sen: 102_000,
            night: 77_000,
            other: 59_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "M-008",
            name: "Dr. Pablo Aguirre Sur",
            ci: "95072843568",
            cargo: "Médico Residente",
            estamento: "Médicos",
            category: "T",
            group: "XX",
            vinculo: "Contrato",
            sex: "M",
            age: "<30",
            basic: 491_000,
            sen: 81_000,
            night: 61_000,
            other: 47_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "M-009",
            name: "Dra. Claudia Benítez Flores",
            ci: "87081218332",
            cargo: "Docente Asistencial",
            estamento: "Médicos",
            category: "T",
            group: "XX",
            vinculo: "Contrato",
            sex: "F",
            age: "30–44",
            basic: 476_000,
            sen: 79_000,
            night: 59_000,
            other: 46_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "OP-001",
            name: "Víctor Márquez Sol",
            ci: "84121298012",
            cargo: "Técnico de Calderas",
            estamento: "Operarios",
            category: "O",
            group: "VIII",
            vinculo: "Plantilla",
            sex: "M",
            age: "30–44",
            basic: 264_000,
            sen: 43_000,
            night: 32_000,
            other: 25_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "OP-002",
            name: "Fabián Cruz Lago",
            ci: "71061619234",
            cargo: "Chofer de Ambulancia",
            estamento: "Operarios",
            category: "O",
            group: "VII",
            vinculo: "Plantilla",
            sex: "M",
            age: "45–59",
            basic: 248_000,
            sen: 41_000,
            night: 30_000,
            other: 23_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "OP-003",
            name: "Marcos Rubio Cima",
            ci: "97070776880",
            cargo: "Electricista de Turno",
            estamento: "Operarios",
            category: "O",
            group: "VI",
            vinculo: "Contrato",
            sex: "M",
            age: "<30",
            basic: 230_000,
            sen: 38_000,
            night: 28_000,
            other: 22_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "SE-001",
            name: "Nuria Gil Montes",
            ci: "64082929355",
            cargo: "Cocinera Dietética",
            estamento: "Servicios",
            category: "S",
            group: "VI",
            vinculo: "Plantilla",
            sex: "F",
            age: "60+",
            basic: 241_000,
            sen: 39_000,
            night: 29_000,
            other: 23_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "SE-002",
            name: "Julia Mora Prado",
            ci: "76030309123",
            cargo: "Encargada de Lavandería",
            estamento: "Servicios",
            category: "S",
            group: "V",
            vinculo: "Plantilla",
            sex: "F",
            age: "45–59",
            basic: 226_000,
            sen: 37_000,
            night: 28_000,
            other: 21_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "SE-003",
            name: "Emilio Vega Norte",
            ci: "62091739444",
            cargo: "Custodio de Turno",
            estamento: "Servicios",
            category: "S",
            group: "IV",
            vinculo: "Plantilla",
            sex: "M",
            age: "60+",
            basic: 215_000,
            sen: 35_000,
            night: 26_000,
            other: 20_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "TC-001",
            name: "Téc. Miguel Ángel Paredes",
            ci: "82040465422",
            cargo: "Técnico en Electromedicina",
            estamento: "Técnicos",
            category: "T",
            group: "X1",
            vinculo: "Plantilla",
            sex: "M",
            age: "45–59",
            basic: 336_000,
            sen: 55_000,
            night: 41_000,
            other: 32_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "TC-002",
            name: "Téc. Paula Ortiz Luna",
            ci: "91081523456",
            cargo: "Técnica de Farmacia",
            estamento: "Técnicos",
            category: "T",
            group: "XIII",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 340_000,
            sen: 56_000,
            night: 42_000,
            other: 32_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "TC-003",
            name: "Téc. Sergio Ibarra Pino",
            ci: "61072843510",
            cargo: "Técnico de Mantenimiento Médico",
            estamento: "Técnicos",
            category: "T",
            group: "XII",
            vinculo: "Plantilla",
            sex: "M",
            age: "60+",
            basic: 325_000,
            sen: 54_000,
            night: 40_000,
            other: 31_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "TC-004",
            name: "Téc. Camila Peña Brisa",
            ci: "99050532444",
            cargo: "Técnica en Optometría",
            estamento: "Técnicos",
            category: "T",
            group: "XI",
            vinculo: "Plantilla",
            sex: "F",
            age: "<30",
            basic: 311_000,
            sen: 51_000,
            night: 38_000,
            other: 30_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "TG-001",
            name: "Lic. Óscar Fuentes Castro",
            ci: "77041410234",
            cargo: "Lic. Imagenología Médica",
            estamento: "Tecnólogos",
            category: "T",
            group: "XVI",
            vinculo: "Plantilla",
            sex: "M",
            age: "45–59",
            basic: 423_000,
            sen: 70_000,
            night: 52_000,
            other: 41_000,
            in_mission: false,
            reported: Some(608_500),
        },
        Seed {
            plaza: "TG-002",
            name: "Lic. Daniela Suárez Eco",
            ci: "89011889012",
            cargo: "Lic. Laboratorio Clínico",
            estamento: "Tecnólogos",
            category: "T",
            group: "XV",
            vinculo: "Plantilla",
            sex: "F",
            age: "30–44",
            basic: 415_000,
            sen: 69_000,
            night: 51_000,
            other: 40_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "TG-003",
            name: "Lic. Mónica Vidal Flor",
            ci: "98090990111",
            cargo: "Lic. Microbiología",
            estamento: "Tecnólogos",
            category: "T",
            group: "XV",
            vinculo: "Plantilla",
            sex: "F",
            age: "<30",
            basic: 389_000,
            sen: 64_000,
            night: 48_000,
            other: 37_000,
            in_mission: false,
            reported: None,
        },
        Seed {
            plaza: "TG-004",
            name: "Lic. Iván Ramos Nube",
            ci: "60110566774",
            cargo: "Lic. Rehabilitación Física",
            estamento: "Tecnólogos",
            category: "T",
            group: "XIV",
            vinculo: "Plantilla",
            sex: "M",
            age: "60+",
            basic: 366_000,
            sen: 60_000,
            night: 45_000,
            other: 35_000,
            in_mission: false,
            reported: None,
        },
    ];

    let mut rows: Vec<WorkerRecord> = seeds
        .into_iter()
        .map(|s| {
            let seniority_years = (s.sen / 10_000).clamp(0, 45) as u16;
            let rem = s.other;
            let (sium, maestria, doc, as_doc, pac_hosp, c_espc, g_elec, ptes_hosp, guayabo) =
                match s.estamento {
                    "Médicos" | "Estomatólogos" => {
                        let m = rem / 3;
                        let after_m = rem - m;
                        let d = after_m / 2;
                        (0, m, d, 0, after_m - d, 0, 0, 0, 0)
                    }
                    "Cuadros" => {
                        let m = rem / 2;
                        (0, m, 0, rem - m, 0, 0, 0, 0, 0)
                    }
                    "Enfermería Superior" | "Enfermería Técnica" => {
                        let si = rem / 2;
                        (si, 0, 0, 0, 0, 0, 0, rem - si, 0)
                    }
                    "Tecnólogos" => {
                        let c = rem / 2;
                        (0, 0, 0, 0, 0, c, rem - c, 0, 0)
                    }
                    _ => (0, 0, 0, 0, 0, 0, 0, 0, rem),
                };
            WorkerRecord {
                period: TEST_ACTIVE_PERIOD.to_string(),
                plaza: s.plaza.to_string(),
                full_name: s.name.to_string(),
                ci: s.ci.to_string(),
                cargo: s.cargo.to_string(),
                estamento: s.estamento.to_string(),
                category: s.category.to_string(),
                salary_group: s.group.to_string(),
                vinculo: s.vinculo.to_string(),
                sex: s.sex,
                age_bracket: s.age,
                basic_cents: s.basic,
                seniority_years,
                seniority_cents: s.sen,
                special_conditions_cents: s.night,
                sium_cents: sium,
                maestria_cents: maestria,
                teaching_cat_cents: doc,
                as_doc_cents: as_doc,
                hospitalized_patients_cents: pac_hosp,
                c_espc_cents: c_espc,
                g_elec_cents: g_elec,
                ptes_hosp_cents: ptes_hosp,
                guayabo_cents: guayabo,
                reported_total_cents: s.reported,
                vacant: false,
                in_mission: s.in_mission,
                estamento_id: None,
                category_id: None,
                vinculo_id: None,
                cargo_id: None,
                extra_cents: HashMap::new(),
            }
        })
        .collect();

    let vacancies = [
        (
            "E-004",
            "Estomatólogo de Guardia",
            "Estomatólogos",
            "T",
            "XIX",
        ),
        (
            "ET-006",
            "Enfermera Técnica de Sala",
            "Enfermería Técnica",
            "T",
            "XI",
        ),
        ("M-010", "Médico de Guardia", "Médicos", "T", "XXII"),
    ];
    for (plaza, cargo, estamento, category, group) in vacancies {
        rows.push(WorkerRecord {
            period: TEST_ACTIVE_PERIOD.to_string(),
            plaza: plaza.to_string(),
            full_name: "Vacante".to_string(),
            ci: String::new(),
            cargo: cargo.to_string(),
            estamento: estamento.to_string(),
            category: category.to_string(),
            salary_group: group.to_string(),
            vinculo: "Plantilla".to_string(),
            sex: "—",
            age_bracket: "—",
            basic_cents: 0,
            seniority_years: 0,
            seniority_cents: 0,
            special_conditions_cents: 0,
            sium_cents: 0,
            maestria_cents: 0,
            teaching_cat_cents: 0,
            as_doc_cents: 0,
            hospitalized_patients_cents: 0,
            c_espc_cents: 0,
            g_elec_cents: 0,
            ptes_hosp_cents: 0,
            guayabo_cents: 0,
            reported_total_cents: None,
            vacant: true,
            in_mission: false,
            estamento_id: None,
            category_id: None,
            vinculo_id: None,
            cargo_id: None,
            extra_cents: HashMap::new(),
        });
    }

    rows
}

pub fn demo_audit_items(workers: &[WorkerRecord]) -> Vec<AuditItem> {
    let mut items = vec![
        AuditItem {
            id: 1,
            rule: "total-vacio".to_string(),
            title: "Total a cobrar vacío en Excel".to_string(),
            severity: Severity::Error,
            plaza: "ES-002".to_string(),
            worker_name: "Lic. Patricia Campos León".to_string(),
            message: "La fila no trae importe total en Excel; los conceptos suman 6 210.00."
                .to_string(),
            actual_value: "Vacío".to_string(),
            suggested_value: "6 210.00".to_string(),
            fix_label: "Completar total".to_string(),
            fix_kind: AuditFixKind::FillTotal,
            resolved: false,
            ignored: false,
            ignore_reason: String::new(),
        },
        AuditItem {
            id: 2,
            rule: "ci-sin-cero".to_string(),
            title: "CI sin cero inicial (10 dígitos)".to_string(),
            severity: Severity::Error,
            plaza: "ET-003".to_string(),
            worker_name: "Téc. Natalia Iglesias Mora".to_string(),
            message: "Al importar desde Excel se perdió el cero inicial del CI.".to_string(),
            actual_value: "3041234517".to_string(),
            suggested_value: "03041234517".to_string(),
            fix_label: "Anteponer cero inicial".to_string(),
            fix_kind: AuditFixKind::PrependZero,
            resolved: false,
            ignored: false,
            ignore_reason: String::new(),
        },
        AuditItem {
            id: 3,
            rule: "suma-no-cuadra".to_string(),
            title: "Total del Excel no cuadra con la suma".to_string(),
            severity: Severity::Error,
            plaza: "M-002".to_string(),
            worker_name: "Dra. Camila Herrera León".to_string(),
            message: "El Excel indica 7 960.00, pero la suma real da 8 310.00 (dif. -350.00)."
                .to_string(),
            actual_value: "7 960.00".to_string(),
            suggested_value: "8 310.00".to_string(),
            fix_label: "Recalcular total".to_string(),
            fix_kind: AuditFixKind::RecalculateSum,
            resolved: false,
            ignored: false,
            ignore_reason: String::new(),
        },
        AuditItem {
            id: 4,
            rule: "grupo-invalido".to_string(),
            title: "Grupo salarial inválido (\"X1\")".to_string(),
            severity: Severity::Error,
            plaza: "TC-001".to_string(),
            worker_name: "Téc. Miguel Ángel Paredes".to_string(),
            message: "Error de escritura (\"X1\" en lugar de \"XI\") fuera de la escala."
                .to_string(),
            actual_value: "X1".to_string(),
            suggested_value: "XI".to_string(),
            fix_label: "Cambiar a XI".to_string(),
            fix_kind: AuditFixKind::FixGroupXi,
            resolved: false,
            ignored: false,
            ignore_reason: String::new(),
        },
        AuditItem {
            id: 5,
            rule: "suma-no-cuadra".to_string(),
            title: "Total del Excel no cuadra con la suma".to_string(),
            severity: Severity::Error,
            plaza: "TG-001".to_string(),
            worker_name: "Lic. Óscar Fuentes Castro".to_string(),
            message: "El Excel indica 6 085.00, pero la suma real da 5 860.00 (dif. +225.00)."
                .to_string(),
            actual_value: "6 085.00".to_string(),
            suggested_value: "5 860.00".to_string(),
            fix_label: "Recalcular total".to_string(),
            fix_kind: AuditFixKind::RecalculateSum,
            resolved: false,
            ignored: false,
            ignore_reason: String::new(),
        },
    ];

    let cis: Vec<&str> = workers
        .iter()
        .filter(|w| !w.vacant)
        .map(|w| w.ci.as_str())
        .collect();
    let mut next_id = 6usize;
    for finding in duplicate_ci_findings(&cis) {
        let Some(w) = workers
            .iter()
            .rev()
            .find(|w| !w.vacant && !w.ci.is_empty() && finding.message.contains(&w.ci))
        else {
            continue;
        };
        let is_authorized_note = w.plaza == "ES-006";
        let (rule, title, severity, msg, suggested, fix_label, fix_kind) = if is_authorized_note {
            (
                "pluriempleo-verificar".to_string(),
                "Plaza secundaria por confirmar".to_string(),
                Severity::Warning,
                format!(
                    "Comparte el CI {} con ES-001 bajo modalidad Pluriempleo.",
                    w.ci
                ),
                "Confirmar expediente".to_string(),
                "Confirmar".to_string(),
                AuditFixKind::ConfirmNote,
            )
        } else {
            (
                finding.rule.to_string(),
                "CI duplicado en plantilla".to_string(),
                finding.severity,
                finding.message,
                format!("Confirmar {}", w.vinculo.to_lowercase()),
                "Verificar vínculo".to_string(),
                AuditFixKind::VerifyLink,
            )
        };
        items.push(AuditItem {
            id: next_id,
            rule,
            title,
            severity,
            plaza: w.plaza.clone(),
            worker_name: w.full_name.clone(),
            message: msg,
            actual_value: if is_authorized_note {
                "2 plazas".to_string()
            } else {
                w.ci.clone()
            },
            suggested_value: suggested,
            fix_label,
            fix_kind,
            resolved: false,
            ignored: false,
            ignore_reason: String::new(),
        });
        next_id += 1;
    }

    items
}

pub fn build_closed_snapshots(active_workers: &[WorkerRecord]) -> Vec<MonthSnapshot> {
    let mut jan: Vec<WorkerRecord> = active_workers
        .iter()
        .map(|w| {
            let mut copy = w.clone();
            copy.period = TEST_PREV_PERIOD.to_string();
            match copy.plaza.as_str() {
                "M-008" | "AD-004" => {
                    copy.vacant = true;
                    copy.full_name = "Vacante".to_string();
                    copy.ci.clear();
                    copy.basic_cents = 0;
                    copy.seniority_years = 0;
                    copy.seniority_cents = 0;
                    copy.special_conditions_cents = 0;
                    copy.sium_cents = 0;
                    copy.maestria_cents = 0;
                    copy.teaching_cat_cents = 0;
                    copy.as_doc_cents = 0;
                    copy.hospitalized_patients_cents = 0;
                    copy.c_espc_cents = 0;
                    copy.g_elec_cents = 0;
                    copy.ptes_hosp_cents = 0;
                    copy.guayabo_cents = 0;
                    copy.reported_total_cents = None;
                }
                "E-004" => {
                    copy.vacant = false;
                    copy.full_name = "Dr. Jorge Mena Ruiz".to_string();
                    copy.ci = "86031245789".to_string();
                    copy.basic_cents = 312_000;
                    copy.seniority_years = 0;
                    copy.seniority_cents = 0;
                    copy.reported_total_cents = Some(312_000);
                }
                "C-001" => {
                    copy.seniority_cents = (copy.seniority_cents - 70_000).max(0);
                    copy.reported_total_cents = None;
                }
                "TG-001" => {
                    copy.basic_cents = (copy.basic_cents - 60_000).max(0);
                    copy.reported_total_cents = None;
                }
                "ES-003" => {
                    copy.in_mission = false;
                }
                _ => {}
            }
            copy
        })
        .collect();
    jan.sort_by(|a, b| a.plaza.cmp(&b.plaza));

    let mut dec = jan.clone();
    for w in &mut dec {
        w.period = TEST_OLDER_PERIOD.to_string();
        match w.plaza.as_str() {
            "OP-002" => {
                w.vacant = true;
                w.full_name = "Vacante".to_string();
                w.ci.clear();
                w.basic_cents = 0;
                w.seniority_cents = 0;
                w.reported_total_cents = None;
            }
            "M-001" => {
                w.basic_cents = (w.basic_cents - 45_000).max(0);
                w.reported_total_cents = None;
            }
            "S-001" => {
                w.seniority_cents = (w.seniority_cents - 22_000).max(0);
                w.reported_total_cents = None;
            }
            _ => {}
        }
    }

    vec![
        MonthSnapshot {
            code: TEST_OLDER_PERIOD.to_string(),
            label: TEST_OLDER_MONTH.to_string(),
            closed: true,
            workers: dec,
        },
        MonthSnapshot {
            code: TEST_PREV_PERIOD.to_string(),
            label: TEST_PREV_MONTH.to_string(),
            closed: true,
            workers: jan,
        },
    ]
}
