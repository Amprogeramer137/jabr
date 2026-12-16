use jabr::i18n::Lang;
use jabr::solver::{self, SolveResponse, Status};

fn run(input: &str) -> SolveResponse {
    solver::solve(input, Lang::En)
}

fn run_fa(input: &str) -> SolveResponse {
    solver::solve(input, Lang::Fa)
}

fn plains(response: &SolveResponse) -> Vec<String> {
    response
        .solutions
        .iter()
        .flat_map(|set| set.assignments.iter())
        .map(|assignment| assignment.plain.clone())
        .collect()
}

fn assignments(response: &SolveResponse) -> Vec<(String, String)> {
    response
        .solutions
        .iter()
        .flat_map(|set| set.assignments.iter())
        .map(|assignment| (assignment.variable.clone(), assignment.plain.clone()))
        .collect()
}

fn assert_solved(input: &str) -> SolveResponse {
    let response = run(input);
    assert_eq!(
        response.status,
        Status::Solved,
        "expected solved for {input}, got {:?}: {:?}",
        response.status,
        response.message
    );
    response
}

#[test]
fn linear_equation() {
    let response = assert_solved("2x + 3 = 11");
    assert_eq!(plains(&response), vec!["4"]);
    assert!(!response.steps.is_empty());
}

#[test]
fn linear_equation_with_fraction_and_decimal() {
    assert_eq!(plains(&assert_solved("0.5x = 1.5")), vec!["3"]);
    assert_eq!(plains(&assert_solved("3(x - 1) = 2x + 4")), vec!["7"]);
}

#[test]
fn uppercase_and_implicit_multiplication() {
    assert_eq!(plains(&assert_solved("2X + 3 = 11")), vec!["4"]);
    assert_eq!(plains(&assert_solved("3(x+1)=12")), vec!["3"]);
}

#[test]
fn quadratic_with_rational_roots() {
    let response = assert_solved("x^2 - 5x + 6 = 0");
    assert_eq!(plains(&response), vec!["2", "3"]);
    assert!(
        response
            .steps
            .iter()
            .any(|step| step.title.contains("discriminant"))
    );
}

#[test]
fn radical_is_fully_simplified() {
    let response = assert_solved("x^2 = 12");
    assert_eq!(plains(&response), vec!["\u{00b1}2\u{221a}3"]);
    assert_eq!(response.solutions[0].assignments[0].approx.len(), 2);
    assert!(
        response.solutions[0].assignments[0]
            .approx
            .iter()
            .all(|value| value.contains('.'))
    );
}

#[test]
fn radical_center_is_simplified() {
    let response = assert_solved("x^2 - 2x - 1 = 0");
    assert_eq!(plains(&response), vec!["1 \u{00b1} \u{221a}2"]);
}

#[test]
fn perfect_square_roots_are_combined() {
    let response = assert_solved("2x^2 = 18");
    assert_eq!(plains(&response), vec!["\u{00b1}3"]);
}

#[test]
fn denominator_is_reduced() {
    let response = assert_solved("3x^2 + 2x - 7 = 0");
    assert_eq!(plains(&response), vec!["(-1 \u{00b1} \u{221a}22)/3"]);
}

#[test]
fn four_plus_two_root_three_over_two_reduces() {
    // (4 ± 2√3)/2 = 2 ± √3
    let response = assert_solved("2x^2 - 8x + 2 = 0");
    assert_eq!(plains(&response), vec!["2 \u{00b1} \u{221a}3"]);
}

#[test]
fn complex_roots_use_i() {
    let response = assert_solved("x^2 + x + 1 = 0");
    assert!(response.complex);
    assert_eq!(plains(&response), vec!["(-1 \u{00b1} i\u{221a}3)/2"]);
    assert!(
        response
            .message
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .contains("complex")
    );
}

#[test]
fn pure_imaginary_roots() {
    let response = assert_solved("x^2 + 1 = 0");
    assert!(response.complex);
    assert_eq!(plains(&response), vec!["\u{00b1}i"]);
}

#[test]
fn cubic_with_rational_roots() {
    let response = assert_solved("x^3 - 6x^2 + 11x - 6 = 0");
    assert_eq!(plains(&response), vec!["1", "2", "3"]);
}

#[test]
fn cubic_with_a_complex_pair_is_exact() {
    // x^3 + 1 = (x + 1)(x^2 - x + 1)
    let response = assert_solved("x^3 + 1 = 0");
    assert!(response.complex);
    assert!(!response.approximate);
    assert_eq!(plains(&response).len(), 3);
    assert_eq!(plains(&response)[0], "-1");
}

#[test]
fn quartic_with_repeated_quadratic_factor() {
    let response = assert_solved("x^4 + 2x^2 + 1 = 0");
    assert!(response.complex);
    let values = plains(&response);
    assert_eq!(values.len(), 2);
    assert_eq!(response.solutions[0].assignments[0].multiplicity, Some(2));
}

#[test]
fn quartic_with_four_rational_roots() {
    let response = assert_solved("x^4 - 5x^2 + 4 = 0");
    assert_eq!(plains(&response), vec!["-2", "-1", "1", "2"]);
}

#[test]
fn quartic_that_splits_into_two_quadratics() {
    // x^4 + 4 = (x^2 - 2x + 2)(x^2 + 2x + 2) → ±1 ± i
    let response = assert_solved("x^4 + 4 = 0");
    assert!(!response.approximate);
    assert_eq!(plains(&response).len(), 4);
    assert!(response.complex);
    assert!(
        response
            .steps
            .iter()
            .any(|step| step.title.contains("quadratic"))
    );
}

#[test]
fn sextic_factors_all_the_way() {
    // x^6 - 1 = (x - 1)(x + 1)(x^2 + x + 1)(x^2 - x + 1)
    let response = assert_solved("x^6 - 1 = 0");
    assert!(!response.approximate);
    assert_eq!(plains(&response).len(), 6);
}

#[test]
fn quintic_without_rational_roots_falls_back_to_numerics() {
    let response = assert_solved("x^5 - x + 1 = 0");
    assert!(response.approximate);
    assert_eq!(plains(&response).len(), 5);
    assert!(
        response
            .steps
            .iter()
            .any(|step| step.detail.as_deref().unwrap_or("").contains("Durand"))
    );
    assert!(!response.warnings.is_empty());
}

#[test]
fn irreducible_cubic_is_solved_numerically() {
    let response = assert_solved("x^3 - 2 = 0");
    assert!(response.approximate);
    let values = plains(&response);
    assert_eq!(values.len(), 3);
    // The real cube root of two is 1.259921...
    assert!(values.iter().any(|value| value.starts_with("1.259")));
}

#[test]
fn irrational_quartic_uses_numerics() {
    // x^4 + x^3 + x^2 + x + 1 has no rational root and no quadratic factor.
    let response = assert_solved("x^4 + x^3 + x^2 + x + 1 = 0");
    assert!(response.approximate);
    assert_eq!(plains(&response).len(), 4);
}

#[test]
fn every_solution_is_checked_by_substitution() {
    let response = assert_solved("x^3 - 6x^2 + 11x - 6 = 0");
    assert!(
        response
            .steps
            .iter()
            .any(|step| step.title.contains("Check the solutions"))
    );
}

#[test]
fn radical_equation_checks_extraneous_roots() {
    let response = assert_solved("sqrt(x + 3) = x - 3");
    assert_eq!(plains(&response), vec!["6"]);
    assert!(!response.warnings.is_empty());
}

#[test]
fn radical_equation_without_solution() {
    let response = run("sqrt(x) = -1");
    assert_eq!(response.status, Status::NoSolution);
}

#[test]
fn simple_radical_equation() {
    assert_eq!(plains(&assert_solved("sqrt(2x+1) = 3")), vec!["4"]);
}

#[test]
fn rational_equation() {
    let response = assert_solved("(2x + 1)/(x - 3) = 4");
    assert_eq!(plains(&response), vec!["13/2"]);
}

#[test]
fn rational_equation_excludes_denominator_roots() {
    let response = run("x/(x - 1) = 1/(x - 1)");
    assert_eq!(response.status, Status::NoSolution);
    let response = assert_solved("(x^2 - 4)/(x - 2) = 0");
    assert_eq!(plains(&response), vec!["-2"]);
}

#[test]
fn system_of_two_linear_equations() {
    let response = assert_solved("x + y = 5; x - y = 1");
    assert_eq!(
        assignments(&response),
        vec![
            ("x".to_string(), "3".to_string()),
            ("y".to_string(), "2".to_string())
        ]
    );
}

#[test]
fn system_with_three_variables() {
    let response = assert_solved("x + y + z = 6; 2x - y + z = 3; x + 2y + z = 8");
    assert_eq!(
        assignments(&response),
        vec![
            ("x".to_string(), "1".to_string()),
            ("y".to_string(), "2".to_string()),
            ("z".to_string(), "3".to_string())
        ]
    );
}

#[test]
fn system_with_fractional_solution() {
    let response = assert_solved("x + y = 1; x - y = 0");
    assert_eq!(
        assignments(&response),
        vec![
            ("x".to_string(), "1/2".to_string()),
            ("y".to_string(), "1/2".to_string())
        ]
    );
}

#[test]
fn system_no_solution() {
    let response = run("x + y = 2; x + y = 3");
    assert_eq!(response.status, Status::NoSolution);
}

#[test]
fn system_infinite_solutions() {
    let response = run("x + y = 5; 2x + 2y = 10");
    assert_eq!(response.status, Status::Infinite);
}

#[test]
fn linear_no_solution_and_identity() {
    assert_eq!(run("x + 1 = x + 2").status, Status::NoSolution);
    assert_eq!(run("2x + 2 = 2(x + 1)").status, Status::Infinite);
}

#[test]
fn constant_equation_cases() {
    assert_eq!(run("2 = 3").status, Status::NoSolution);
    assert_eq!(run("2 = 2").status, Status::Infinite);
}

#[test]
fn invalid_syntax_is_reported_as_an_error() {
    for input in [
        "x^2 + = 3",
        "2x + 3 =",
        "(x + 1 = 2",
        "x^2 + 1 = = 0",
        "1.2.3x = 4",
        "x = ",
        "@ = 2",
        "x^2 + 1",
    ] {
        let response = run(input);
        assert_eq!(
            response.status,
            Status::Error,
            "expected error for {input}, got {:?}",
            response.status
        );
        assert!(response.message.is_some());
    }
}

#[test]
fn division_by_zero_is_reported() {
    let response = run("1/0 = x");
    assert_eq!(response.status, Status::Error);
    assert!(
        response
            .message
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .contains("division by zero")
    );
}

#[test]
fn unsupported_functions_are_reported() {
    let response = run("sinh(x) = 0");
    assert_eq!(response.status, Status::Error);
    assert!(
        response
            .message
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .contains("not supported")
    );
}

#[test]
fn logarithmic_equations_are_solved() {
    assert_eq!(plains(&assert_solved("log(x) = 2")), vec!["100"]);
    assert_eq!(plains(&assert_solved("ln(x) = -1")), vec!["1/e"]);
    assert_eq!(
        plains(&assert_solved("ln(x) + ln(x - 1) = ln(2)")),
        vec!["2"]
    );
    assert_eq!(plains(&assert_solved("log(x^2) = 2")), vec!["-10", "10"]);

    // A fractional right-hand side must not be truncated into a wrong answer.
    let fractional = assert_solved("log(x) = 1/2");
    assert!(fractional.approximate);
    assert!(
        fractional.solutions[0].assignments[0]
            .plain
            .starts_with("3.162")
    );
}

#[test]
fn exponential_equations_are_solved() {
    assert_eq!(plains(&assert_solved("2^x = 8")), vec!["3"]);
    assert_eq!(plains(&assert_solved("2^(x+1) = 8")), vec!["2"]);
    assert_eq!(
        plains(&assert_solved("e^(2x - 1) = 7")),
        vec!["(ln(7) + 1)/2"]
    );
    assert_eq!(
        plains(&assert_solved("4^x - 3*2^x + 2 = 0")),
        vec!["0", "1"]
    );
    assert_eq!(plains(&assert_solved("e^x + e^(-x) = 2")), vec!["0"]);
    assert_eq!(plains(&assert_solved("e^x = e^3")), vec!["3"]);
    assert_eq!(plains(&assert_solved("2^x + 2^(x+1) = 24")), vec!["3"]);

    let impossible = run("2^x = -4");
    assert_eq!(impossible.status, Status::NoSolution);
}

#[test]
fn trigonometric_equations_return_general_families() {
    let sine = assert_solved("sin(x) = 1/2");
    assert_eq!(sine.category, "Trigonometric equation");
    assert!(sine.headline.contains("General solution"));
    let plain = &plains(&sine)[0];
    assert!(plain.contains("π/6") && plain.contains("5π/6") && plain.contains("k ∈ ℤ"));

    // Tangent is unbounded: clamping it to [-1, 1] would give the wrong angle.
    assert_eq!(
        plains(&assert_solved("tan(x) = sqrt(3)")),
        vec!["π/3 + kπ  (k ∈ ℤ)"]
    );
    assert_eq!(
        plains(&assert_solved("cos(x) = cos(2x)")),
        vec!["2kπ  ∨  2kπ/3  (k ∈ ℤ)"]
    );
    assert_eq!(
        plains(&assert_solved("sin(2x) = 1/2")),
        vec!["π/12 + kπ  ∨  5π/12 + kπ  (k ∈ ℤ)"]
    );

    let polynomial = assert_solved("2sin^2(x) - 3sin(x) + 1 = 0");
    assert!(plains(&polynomial)[0].contains("π/2"));

    let identity = run("sin(x)^2 + cos(x)^2 = 1");
    assert_eq!(identity.status, Status::Infinite);
}

#[test]
fn transcendental_constant_expressions_are_evaluated() {
    let response = assert_solved("sin(0)");
    assert_eq!(plains(&response), vec!["0"]);
    assert!(response.approximate);

    let tau = assert_solved("2*pi");
    assert!(tau.solutions[0].assignments[0].plain.starts_with("6.283"));
}

#[test]
fn unicode_input_works() {
    assert_eq!(
        plains(&assert_solved("x\u{00b2} = 12")),
        vec!["\u{00b1}2\u{221a}3"]
    );
    assert_eq!(plains(&assert_solved("\u{221a}(x + 3) = x - 3")), vec!["6"]);
}

#[test]
fn power_star_star_works() {
    assert_eq!(plains(&assert_solved("x**2 = 9")), vec!["\u{00b1}3"]);
}

#[test]
fn expression_evaluation_is_exact() {
    let response = assert_solved("2 + 3 * 4");
    assert_eq!(plains(&response), vec!["14"]);
    let response = assert_solved("1/4 + 1/4");
    assert_eq!(plains(&response), vec!["1/2"]);
}

#[test]
fn every_solution_has_copy_friendly_plain_and_latex() {
    let response = assert_solved("x^2 = 12");
    let assignment = &response.solutions[0].assignments[0];
    assert!(assignment.plain.contains('\u{221a}'));
    assert!(assignment.latex.contains("\\sqrt{3}"));
    assert!(assignment.latex.contains("\\pm"));
    assert!(!assignment.approx.is_empty());
}

#[test]
fn steps_exist_for_all_supported_categories() {
    for input in [
        "2x + 3 = 11",
        "x^2 - 5x + 6 = 0",
        "sqrt(x + 3) = x - 3",
        "(2x + 1)/(x - 3) = 4",
        "x^3 - 6x^2 + 11x - 6 = 0",
        "x^4 + 4 = 0",
        "x^5 - x + 1 = 0",
        "x + y = 5; x - y = 1",
    ] {
        let response = assert_solved(input);
        assert!(!response.steps.is_empty(), "missing steps for {input}");
    }
}

#[test]
fn empty_input_is_friendly() {
    let response = run("   ");
    assert_eq!(response.status, Status::Error);
    assert!(
        response
            .message
            .as_deref()
            .unwrap_or("")
            .contains("Type an equation")
    );
}

// ------------------------------------------------------------------ Persian --

#[test]
fn persian_headline_category_and_steps() {
    let response = run_fa("x^2 - 5x + 6 = 0");
    assert_eq!(response.status, Status::Solved);
    assert_eq!(response.category, "معادلهٔ درجه دوم");
    assert_eq!(response.headline, "دو جواب حقیقی");
    assert!(response.steps.iter().all(|step| !step.title.is_ascii()));
    assert!(
        response
            .steps
            .iter()
            .any(|step| step.title.contains("فرم استاندارد"))
    );
}

#[test]
fn persian_higher_degree_walkthrough() {
    let response = run_fa("x^3 - 6x^2 + 11x - 6 = 0");
    assert_eq!(response.category, "معادلهٔ درجه سوم");
    assert_eq!(plains(&response), vec!["1", "2", "3"]);
    assert!(
        response
            .steps
            .iter()
            .any(|step| step.title.contains("گویا"))
    );
    assert!(
        response
            .steps
            .iter()
            .any(|step| step.title.contains("بررسی جواب‌ها"))
    );
}

#[test]
fn persian_errors_are_translated() {
    let response = run_fa("floor(x) = 0");
    assert_eq!(response.status, Status::Error);
    assert!(
        response
            .message
            .as_deref()
            .unwrap_or("")
            .contains("پشتیبانی")
    );

    let response = run_fa("2 = 3");
    assert_eq!(response.headline, "جوابی وجود ندارد");
}

#[test]
fn persian_transcendental_answers_are_translated() {
    let logarithmic = run_fa("log(x) = 2");
    assert_eq!(logarithmic.category, "معادلهٔ لگاریتمی");

    let trigonometric = run_fa("sin(x) = 1/2");
    assert_eq!(trigonometric.category, "معادلهٔ مثلثاتی");
    assert!(trigonometric.headline.contains("جواب کلی"));
}

#[test]
fn persian_approximate_warning_is_translated() {
    let response = run_fa("x^5 - x + 1 = 0");
    assert!(response.approximate);
    assert!(
        response
            .warnings
            .iter()
            .any(|warning| warning.contains("عددی"))
    );
}

#[test]
fn language_switch_keeps_the_same_answers() {
    let english = run("x^4 + 4 = 0");
    let persian = run_fa("x^4 + 4 = 0");
    assert_eq!(plains(&english), plains(&persian));
    assert_ne!(english.headline, persian.headline);
}
