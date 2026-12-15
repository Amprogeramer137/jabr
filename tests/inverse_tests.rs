use jabr::i18n::Lang;
use jabr::solver::{self, SolveResponse, Status};

fn invert(input: &str) -> SolveResponse {
    solver::invert(input, Lang::En)
}

fn invert_fa(input: &str) -> SolveResponse {
    solver::invert(input, Lang::Fa)
}

fn plain(response: &SolveResponse) -> String {
    response
        .solutions
        .iter()
        .flat_map(|set| set.assignments.iter())
        .map(|assignment| assignment.plain.clone())
        .collect::<Vec<_>>()
        .join(", ")
}

fn variable(response: &SolveResponse) -> String {
    response
        .solutions
        .iter()
        .flat_map(|set| set.assignments.iter())
        .map(|assignment| assignment.variable.clone())
        .collect::<Vec<_>>()
        .join(", ")
}

fn message(response: &SolveResponse) -> &str {
    response.message.as_deref().unwrap_or("")
}

fn assert_inverse(input: &str, expected_plain: &str) -> SolveResponse {
    let response = invert(input);
    assert_eq!(
        response.status,
        Status::Solved,
        "{input}: {:?}",
        response.message
    );
    assert_eq!(variable(&response), "f^-1(x)", "{input}");
    assert_eq!(plain(&response), expected_plain, "{input}");
    assert!(!response.steps.is_empty(), "{input}: no steps");
    assert_eq!(response.category, "Inverse function", "{input}");
    response
}

#[test]
fn linear_inverse_from_definition() {
    let response = assert_inverse("f(x) = 2x + 3", "(x - 3)/2");
    assert_eq!(response.headline, "Single branch");
    assert!(message(&response).contains("Domain of the inverse: all real numbers"));
    assert!(message(&response).contains("Range of the inverse: all real numbers"));
}

#[test]
fn inverse_accepts_every_input_form() {
    assert_inverse("f(x) = 2x + 3", "(x - 3)/2");
    assert_inverse("inverse(2x + 3)", "(x - 3)/2");
    assert_inverse("inv(2x + 3)", "(x - 3)/2");
    assert_inverse("inv x^2", "±sqrt(x)");
    assert_inverse("y = 3x - 4", "(x + 4)/3");
    assert_inverse("x^2 - 5x + 6", "(5 ± sqrt(4x + 1))/2");
}

#[test]
fn fractional_coefficients_are_cleared() {
    assert_inverse("f(x) = (x/2) + 1/3", "(6x - 2)/3");
    assert_inverse("f(x) = 0.5x + 1/3", "(6x - 2)/3");
}

#[test]
fn solve_routes_function_definitions_to_the_inverse_tool() {
    let inverse = solver::solve("f(x) = 2x + 3", Lang::En);
    assert_eq!(inverse.category, "Inverse function");
    assert_eq!(plain(&inverse), "(x - 3)/2");

    let wrapped = solver::solve("inverse(2x + 3)", Lang::En);
    assert_eq!(wrapped.category, "Inverse function");
    assert_eq!(plain(&wrapped), "(x - 3)/2");

    // Ordinary equations must keep their original behaviour.
    let quadratic = solver::solve("x^2 = 9", Lang::En);
    assert_eq!(quadratic.category, "Quadratic equation");

    let linear = solver::solve("y = 5", Lang::En);
    assert_eq!(linear.category, "Linear equation");
}

#[test]
fn mobius_inverse_reports_domain_and_range() {
    let response = assert_inverse("f(x) = (2x + 1)/(x - 3)", "(3x + 1)/(x - 2)");
    assert!(message(&response).contains("Domain of the inverse: x ≠ 2"));
    assert!(message(&response).contains("Range of the inverse: x ≠ 3"));

    let simple = assert_inverse("f(x) = 1/(x - 1)", "(x + 1)/x");
    assert!(message(&simple).contains("Domain of the inverse: x ≠ 0"));
    assert!(message(&simple).contains("Range of the inverse: x ≠ 1"));
}

#[test]
fn quadratic_inverse_has_two_branches_and_exact_domain() {
    let response = assert_inverse("f(x) = x^2 - 5x + 6", "(5 ± sqrt(4x + 1))/2");
    assert_eq!(response.headline, "Two branches");
    assert!(message(&response).contains("Domain of the inverse: x ≥ −1/4"));
    assert!(message(&response).contains("x = 5/2"));
}

#[test]
fn quadratic_square_factors_are_pulled_out() {
    assert_inverse("f(x) = 4x^2 - 4x + 1", "(1 ± sqrt(x))/2");
    assert_inverse("f(x) = 3x^2 + 2x - 7", "(-1 ± sqrt(3x + 22))/3");
}

#[test]
fn negative_leading_quadratic_domain_points_down() {
    let response = assert_inverse("f(x) = -x^2 + 1", "±sqrt(-x + 1)");
    assert_eq!(response.headline, "Two branches");
    assert!(message(&response).contains("Domain of the inverse: x ≤ 1"));
}

#[test]
fn cubic_and_higher_affine_powers() {
    assert_inverse("f(x) = x^3 + 1", "∛(x - 1)");
    assert_inverse("f(x) = x^5", "x^(1/5)");
}

#[test]
fn even_power_inverse_is_two_branched() {
    let response = assert_inverse("f(x) = x^4", "±∜(x)");
    assert_eq!(response.headline, "Two branches");
    assert!(message(&response).contains("Domain of the inverse: x ≥ 0"));
}

#[test]
fn reciprocal_power_inverse() {
    let response = assert_inverse("f(x) = 1/x^2", "±sqrt(1/x)");
    assert_eq!(response.headline, "Two branches");
    assert!(message(&response).contains("Domain of the inverse: x > 0"));
    assert!(message(&response).contains("Range of the inverse: x ≠ 0"));

    assert_inverse("f(x) = 2/(x + 1)^3 - 4", "-1 + ∛(2/(x + 4))");
}

#[test]
fn simple_radical_inverse() {
    assert_inverse("f(x) = sqrt(x + 3)", "x^2 - 3");
    assert_inverse("f(x) = 2sqrt(x + 1) - 3", "(x^2 + 6x + 5)/4");
}

#[test]
fn quadratic_rational_inverse() {
    let response = assert_inverse("f(x) = (x^2 + 1)/x", "(x ± sqrt(x^2 - 4))/2");
    assert!(message(&response).contains("x ≤ -2 or x ≥ 2"));
    assert!(message(&response).contains("except x = 0"));

    let reciprocal = assert_inverse("f(x) = 1/(x^2 + 1)", "(±sqrt(-x^2 + x))/x");
    assert!(message(&reciprocal).contains("0 < x ≤ 1"));
}

#[test]
fn cancelling_a_common_factor_keeps_the_hole_out() {
    let response = assert_inverse("f(x) = (x^2 - 4)/(x - 2)", "x - 2");
    assert!(message(&response).contains("x ≠ 4"));
    assert!(message(&response).contains("x ≠ 2"));
    let details = response
        .steps
        .iter()
        .filter_map(|step| step.detail.clone())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(details.contains("removable hole"));
}

#[test]
fn constant_function_has_no_inverse() {
    let response = invert("f(x) = 5");
    assert_eq!(response.status, Status::NoSolution);
    assert_eq!(response.headline, "This function has no inverse");
    assert!(message(&response).contains("constant function"));

    let degenerate = invert("f(x) = (x + 1)/(x + 1)");
    assert_eq!(degenerate.status, Status::NoSolution);
}

#[test]
fn higher_degree_without_closed_form_is_unsupported() {
    for input in [
        "f(x) = x^5 + x",
        "f(x) = x^3 - 6x^2 + 11x - 6",
        "f(x) = (x^2 + x)/(x^2 + 1)",
    ] {
        let response = invert(input);
        assert_eq!(response.status, Status::Unsupported, "{input}");
        assert!(response.solutions.is_empty(), "{input}");
        assert!(response.hint.is_some(), "{input}");
    }
}

#[test]
fn invalid_function_input_is_reported() {
    let dependent = invert("f(x) = x + y");
    assert_eq!(dependent.status, Status::Error);
    assert!(message(&dependent).contains("'y'"));

    let empty = invert("f(x) = ");
    assert_eq!(empty.status, Status::Error);
    assert!(message(&empty).contains("missing"));
}

#[test]
fn parameter_name_is_respected() {
    let response = assert_inverse("f(t) = 3t + 1", "(x - 1)/3");
    assert_eq!(variable(&response), "f^-1(x)");
}

#[test]
fn persian_inverse_is_translated() {
    let response = invert_fa("f(x) = x^2 - 5x + 6");
    assert_eq!(response.status, Status::Solved);
    assert_eq!(response.category, "تابع وارون");
    assert_eq!(response.headline, "دو شاخه");
    assert!(
        response
            .steps
            .iter()
            .any(|step| step.title.contains("دلتا"))
    );
    assert!(message(&response).contains("دامنهٔ تابع وارون"));
    assert!(plain(&response) == "(5 ± sqrt(4x + 1))/2");
}

#[test]
fn persian_errors_and_domain_notes_are_translated() {
    let invalid = invert_fa("f(x) = x + y");
    assert_eq!(invalid.status, Status::Error);
    assert_eq!(invalid.headline, "ورودی تابع درست نیست");
    assert!(message(&invalid).contains("y"));

    let constant = invert_fa("f(x) = 5");
    assert_eq!(constant.status, Status::NoSolution);
    assert_eq!(constant.headline, "این تابع وارون‌پذیر نیست");

    let unsupported = invert_fa("f(x) = x^5 + x");
    assert_eq!(unsupported.status, Status::Unsupported);
    assert!(unsupported.headline.contains("وارون"));
}

#[test]
fn language_switch_keeps_the_same_inverse() {
    let en = invert("f(x) = (2x + 1)/(x - 3)");
    let fa = invert_fa("f(x) = (2x + 1)/(x - 3)");
    assert_eq!(plain(&en), plain(&fa));
    assert_eq!(variable(&en), variable(&fa));
    assert_eq!(en.headline, "Single branch");
    assert_eq!(fa.headline, "یک شاخه");
    assert_ne!(message(&en), message(&fa));
}
