use super::*;
use serde_json::json;

const AT: &str = "2026-12-28T10:00:00Z";
const URL: &str = "https://github.com/loja/site/pull/7#issuecomment-1";

/// The plan its statuses tell of, planned at [`AT`].
fn plan() -> Plan {
    let status = json!([{
        "context": "atlantis/plan", "state": "SUCCESS", "description": "2/2 projects planned successfully.",
        "createdAt": AT, "creator": {"login": "atlantis-loja[bot]"}
    }, {
        "context": "atlantis/plan: rede", "state": "SUCCESS", "description": "Plan: 1 to add, 0 to change, 0 to destroy.",
        "createdAt": AT, "creator": {"login": "atlantis-loja[bot]"}
    }]);
    from_statuses(&status).unwrap()
}

fn read_all(bodies: &[(&str, &str)]) -> Sheets {
    let comments: Vec<Comment> = bodies
        .iter()
        .map(|(body, created_at)| Comment {
            body,
            url: URL,
            created_at,
        })
        .collect();
    sheets(&comments, &plan()).unwrap()
}

/// One project's plan, its Terraform text as given.
fn one(text: &str) -> Sheet {
    let body = format!("Ran Plan for project: `rede` dir: `infra/production/sa-east-1/rede` workspace: `default`\n\n<details><summary>Show Output</summary>\n\n```diff\n{text}\n```\n</details>\n\n* :arrow_forward: To **apply** this plan, comment:\n    ```shell\n    atlantis apply -p rede\n    ```\n");
    read_all(&[(&body, AT)]).projects.remove(0)
}

fn field<'a>(resource: &'a Resource, name: &str) -> &'a Field {
    let found = resource.fields.iter().find(|f| f.name == name);
    found.unwrap_or_else(|| panic!("no {name} in {:?}", resource.fields))
}

fn text(value: &str) -> Option<Shown> {
    Some(Shown::Text(value.into()))
}

#[test]
fn a_resource_is_told_field_by_field() {
    let sheet = one(r#"
  # aws_lambda_function.envio must be replaced
-/+ resource "aws_lambda_function" "envio" {
      ~ arn           = "arn:antes" -> (known after apply)
      ~ function_name = "a -> b" -> "envio" # forces replacement
      ~ timeout       = 3 -> 10
      - runtime       = "nodejs20.x" -> null
        id            = "envio"
      + environment {
          + variables = (sensitive value)
        }
        # (12 unchanged attributes hidden)

        # (2 unchanged blocks hidden)
    }

Plan: 1 to add, 0 to change, 1 to destroy."#);
    assert!(!sheet.told.odd && !sheet.told.failed && sheet.production);
    let [resource] = &sheet.resources[..] else {
        panic!()
    };
    assert_eq!((resource.op, resource.same), (Act::Replace, 15));
    assert_eq!(resource.kind, "aws_lambda_function");
    assert_eq!(resource.later, ["arn"]);
    let name = field(resource, "function_name");
    assert_eq!(
        (&name.before, &name.after),
        (&text("\"a -> b\""), &text("\"envio\""))
    );
    assert!(name.forces && !field(resource, "timeout").forces);
    assert_eq!(field(resource, "runtime").after, None);
    assert_eq!(
        field(resource, "environment.variables").after,
        Some(Shown::Hidden)
    );
}

#[test]
fn a_policy_is_told_as_lines_in_and_out() {
    let sheet = one(r#"
  # aws_iam_role_policy.envio will be updated in-place
  ~ resource "aws_iam_role_policy" "envio" {
        id     = "envio"
      ~ policy = jsonencode(
          ~ {
              ~ Statement = [
                  ~ {
                      ~ Action = "ses:SendEmail" -> "sqs:SendMessage"
                        Effect = "Allow"
                    },
                ]
            }
        )
    }

Plan: 0 to add, 1 to change, 0 to destroy."#);
    assert!(!sheet.told.odd);
    let policy = field(&sheet.resources[0], "policy");
    let said = policy.diff.join("\n");
    assert!(
        said.contains("Action = \"ses:SendEmail\"")
            && said.contains("Action = \"sqs:SendMessage\"")
    );
    assert_eq!(policy.diff.iter().filter(|l| l.starts_with('-')).count(), 1);
    assert_eq!(policy.diff.iter().filter(|l| l.starts_with('+')).count(), 1);
}

#[test]
fn a_text_of_many_lines_does_not_end_the_resource() {
    let sheet = one(r#"
  # aws_instance.web will be created
  + resource "aws_instance" "web" {
      + user_data = <<-EOT
            if true; then {
            }
            }
        EOT
      + ami       = "ami-1"
    }

  # aws_instance.outra will be created
  + resource "aws_instance" "outra" {
      + ami = "ami-2"
    }

Plan: 2 to add, 0 to change, 0 to destroy."#);
    assert!(!sheet.told.odd);
    assert_eq!(sheet.resources.len(), 2);
    assert_eq!(field(&sheet.resources[0], "ami").after, text("\"ami-1\""));
    assert_eq!(field(&sheet.resources[0], "user_data").diff.len(), 3);
}

#[test]
fn terragrunt_s_prefixes_and_preparation_are_left_apart() {
    let sheet = one("10:00:01.100 INFO   Downloading Terraform configurations\n10:00:02.100 STDOUT [rede] terraform1.14.8: Initializing the backend...\n10:00:03.100 STDOUT [rede] terraform1.14.8: aws_vpc.rede: Refreshing state... [id=vpc-1]\n10:00:04.100 STDOUT [rede] terraform1.14.8:   # aws_vpc.rede will be destroyed\n10:00:04.100 STDOUT [rede] terraform1.14.8:   # (because aws_vpc.rede is not in configuration)\n10:00:04.100 STDOUT [rede] terraform1.14.8:   - resource \"aws_vpc\" \"rede\" {\n10:00:04.100 STDOUT [rede] terraform1.14.8:       - cidr_block = \"10.0.0.0/16\" -> null\n10:00:04.100 STDOUT [rede] terraform1.14.8:     }\n10:00:04.100 STDOUT [rede] terraform1.14.8: \n10:00:04.100 STDOUT [rede] terraform1.14.8: Plan: 0 to add, 0 to change, 1 to destroy.");
    assert!(!sheet.told.odd);
    assert_eq!(sheet.told.noise.lines().count(), 3);
    assert!(sheet
        .told
        .text
        .starts_with("  # aws_vpc.rede will be destroyed\n"));
    assert_eq!(sheet.resources[0].op, Act::Destroy);
    assert!(sheet.resources[0]
        .why
        .as_deref()
        .unwrap()
        .starts_with("because"));
    assert_eq!(
        field(&sheet.resources[0], "cidr_block").before,
        text("\"10.0.0.0/16\"")
    );
}

#[test]
fn a_plan_split_in_comments_is_joined_where_it_was_cut() {
    let first = "Ran Plan for 2 projects:\n\n1. project: `rede` dir: `rede` workspace: `default`\n1. project: `fila` dir: `fila` workspace: `default`\n\n### 1. project: `rede` dir: `rede` workspace: `default`\n<details><summary>Show Output</summary>\n\n```diff\n  # aws_vpc.rede will be created\n  + resource \"aws_vpc\" \"rede\" {\n      + cidr_block = \"10.0\n```\n</details>\n<br>\n\n**Warning**: Output length greater than max comment size. Continued in next comment.";
    let second = "Continued plan output from previous comment.\n<details><summary>Show Output</summary>\n\n```diff\n.0.0/16\"\n    }\n\nPlan: 1 to add, 0 to change, 0 to destroy.\n```\n</details>\n\n### 2. project: `fila` dir: `fila` workspace: `default`\n```diff\nNo changes. Your infrastructure matches the configuration.\n```\n### Plan Summary\n\n2 projects";
    let sheets = read_all(
        &[
            (first, AT),
            (second, AT),
            ("Ran Plan for something said by another", "x"),
        ][..2],
    );
    assert!(sheets.current && !sheets.cut);
    let [rede, fila] = &sheets.projects[..] else {
        panic!()
    };
    assert!(!rede.told.odd && !fila.told.odd && fila.no_changes);
    assert_eq!(
        field(&rede.resources[0], "cidr_block").after,
        text("\"10.0.0.0/16\"")
    );
}

#[test]
fn outputs_change_in_the_plan_and_have_values_once_applied() {
    let planned = "Ran Plan for project: `rede` dir: `rede` workspace: `default`\n```diff\nChanges to Outputs:\n  + fila  = (known after apply)\n  ~ nome  = \"a\" -> \"b\"\n  - velho = \"x\" -> null\n\nYou can apply this plan to save these new output values.\n```";
    let applied = "Ran Apply for project: `rede` dir: `rede` workspace: `default`\n\n```diff\nApply complete! Resources: 1 added, 0 changed, 0 destroyed.\n\nOutputs:\n\nfila = \"https://fila\"\nsenha = <sensitive>\nredes = [\n  \"a\",\n  \"b\",\n]\n```";
    let sheets = read_all(&[
        (planned, AT),
        ("Bom!", AT),
        (applied, "2026-12-28T11:00:00Z"),
    ]);
    let rede = &sheets.projects[0];
    assert!(!rede.told.odd);
    let names: Vec<&str> = rede.outputs.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["fila", "nome", "velho"]);
    assert_eq!(rede.outputs[0].after, Some(Shown::Later));
    let done = rede.applied.as_ref().unwrap();
    assert_eq!(done.at, "2026-12-28T11:00:00Z");
    let after: Vec<_> = done.outputs.iter().map(|o| o.after.clone()).collect();
    assert_eq!(
        after,
        [
            text("\"https://fila\""),
            Some(Shown::Hidden),
            text("[\n  \"a\",\n  \"b\",\n]")
        ]
    );
}

#[test]
fn a_value_that_looks_like_a_credential_is_covered_everywhere() {
    let key = format!("AKIA{}", "ABCDEFGHIJKLMNOP");
    let sheet = one(&format!("  # aws_x.y will be created\n  + resource \"aws_x\" \"y\" {{\n      + chave    = \"{key}\"\n      + password = \"abacate-99\"\n      + config   = jsonencode(\n            {{\n              + outra = \"{key}\"\n            }}\n        )\n    }}\n\n╷\n│ Warning: usa {key}\n╵\nPlan: 1 to add, 0 to change, 0 to destroy."));
    let resource = &sheet.resources[0];
    assert_eq!(
        field(resource, "chave").after,
        Some(Shown::Covered(format!("\"{key}\"")))
    );
    assert!(matches!(
        field(resource, "password").after,
        Some(Shown::Covered(_))
    ));
    // Uncovered only by the click on its own field.
    assert!(!format!("{:?}", field(resource, "config")).contains(&key));
    let told = format!("{:?}", sheet.told);
    assert!(!told.contains(&key) && !told.contains("abacate"));
}

#[test]
fn warnings_and_errors_are_told_once_and_errors_first() {
    let warning = "╷\n│ Warning: Argument is deprecated\n│ \n│   with aws_x.y,\n╵\n";
    let body = format!("Ran Plan for project: `rede` dir: `rede` workspace: `default`\n**Plan Error**\n```\n{warning}{warning}╷\n│ Error: sem permissão\n╵\n10:00:01.000 ERROR  terragrunt parou\n10:00:01.000 ERROR  saiu com 1\n```");
    let sheet = read_all(&[(&body, AT)]).projects.remove(0);
    assert!(sheet.told.failed && !sheet.told.odd);
    let said: Vec<_> = sheet
        .told
        .notices
        .iter()
        .map(|n| (n.error, n.title.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            (true, "sem permissão"),
            (true, "terragrunt parou"),
            (false, "Argument is deprecated")
        ]
    );
}

#[test]
fn a_warning_right_after_the_outputs_is_not_lost() {
    let sheet = one("Changes to Outputs:\n  + a = 1\n╷\n│ Warning: velho\n╵");
    assert_eq!((sheet.outputs.len(), sheet.told.notices.len()), (1, 1));
}

#[test]
fn what_is_not_understood_is_said_and_kept_in_the_text() {
    // Fewer resources than Terraform counts, and words never seen.
    let few = one("  # aws_x.y will be reinvented\n\nPlan: 1 to add, 0 to change, 0 to destroy.");
    assert!(few.told.odd && few.told.text.contains("will be reinvented"));
    assert!(one("algo novo").told.odd);
    // Cut in the middle of a resource.
    assert!(
        one("  # aws_x.y will be created\n  + resource \"aws_x\" \"y\" {\n      + a = 1")
            .told
            .odd
    );
}

#[test]
fn an_older_plan_is_not_taken_for_the_current_one() {
    let body =
        "Ran Plan for project: `rede` dir: `rede` workspace: `default`\n```\nNo changes.\n```";
    assert!(!read_all(&[(body, "2026-12-27T10:00:00Z")]).current);
}

#[test]
fn only_the_account_of_the_plan_s_status_is_read() {
    let body =
        "Ran Plan for project: `rede` dir: `rede` workspace: `default`\n```\nNo changes.\n```";
    let answer = |login: &str| {
        json!({"data": {"node": {"comments": {"nodes": [
            {"body": body, "url": URL, "createdAt": AT, "author": {"login": login}}
        ]}}}})
        .to_string()
    };
    let plan = plan();
    assert!(read_sheets(&answer(&plan.author), &plan).unwrap().is_some());
    assert_eq!(read_sheets(&answer("ana"), &plan), Some(None));
    assert_eq!(read_sheets("nada", &plan), None);
}

#[test]
fn a_strange_text_never_breaks_the_reader() {
    for odd in [
        "╷",
        "  # a will be created",
        "Outputs:",
        "Changes to Outputs:",
        "~",
        "  # a.b will be created\n  + resource \"a\" \"b\" {\n+ é = <<EOT",
        "Plan: x",
        "99:é",
    ] {
        one(odd);
        let applied = format!("Ran Plan for dir: `a` workspace: `b`\nx\n\nRan\n```\n{odd}");
        read_all(&[
            (&applied, AT),
            (&applied.replace("Ran Plan", "Ran Apply"), AT),
        ]);
    }
}

/// One resource changed, by the lines of its block.
fn changed(lines: &str) -> Sheet {
    one(&format!("  # aws_x.y will be updated in-place\n  ~ resource \"aws_x\" \"y\" {{\n{lines}\n    }}\n\nPlan: 0 to add, 1 to change, 0 to destroy."))
}

#[test]
fn both_sides_of_a_changed_credential_are_covered() {
    let sheet = changed("      ~ password = \"velha-1234\" -> \"nova-5678\"\n      ~ env = [\n          ~ {\n                name  = \"DB_PASSWORD\"\n              ~ value = \"cedo-1234\" -> \"tarde-5678\"\n            },\n        ]\n      ~ variavel {\n            name  = \"DB_SENHA\"\n          ~ value = \"antes-1234\" -> \"depois-5678\"\n        }");
    let env = field(&sheet.resources[0], "env").diff.join("\n");
    for secret in ["velha", "nova", "cedo", "tarde", "antes", "depois"] {
        assert!(!sheet.told.text.contains(secret), "{secret}");
        assert!(!env.contains(secret), "{secret}");
    }
    assert!(sheet.told.text.contains("\"DB_PASSWORD\""));
    assert!(matches!(
        field(&sheet.resources[0], "variavel.value").after,
        Some(Shown::Covered(_))
    ));
}

#[test]
fn a_credential_is_covered_in_names_reasons_and_cut_texts() {
    let key = format!("ghp_{}", "a1".repeat(18));
    let long = "x ".repeat(95);
    let sheet = one(&format!("  # aws_x.y[\"{key}\"] will be created\n  # (because of {key})\n  + resource \"aws_x\" \"y\" {{\n      + a = 1\n    }}\n\n╷\n│ Warning: {long}{key}\n╵\nPlan: 1 to add, 0 to change, 0 to destroy."));
    let said = format!("{sheet:?}");
    assert!(!said.contains("a1a1"), "{said}");
    let refused = format!("Ran Plan for project: `rede` dir: `rede` workspace: `default`\n**Plan Failed**: {long}{key}");
    let sheet = read_all(&[(&refused, AT)]).projects.remove(0);
    assert!(sheet.told.failed && !format!("{sheet:?}").contains("a1a1"));
}

#[test]
fn what_nobody_sees_is_taken_out_of_names_and_values() {
    let sheet = changed("      ~ no\u{200b}me = \"a\u{202e}b\" -> \"c\"");
    assert_eq!(field(&sheet.resources[0], "nome").before, text("\"ab\""));
}

#[test]
fn a_box_without_its_end_leaves_what_follows() {
    let sheet = one("╷\n│ Warning: velho\n│ \n\n  # aws_x.y will be destroyed\n  - resource \"aws_x\" \"y\" {\n    }\n\nPlan: 0 to add, 0 to change, 1 to destroy.");
    assert_eq!((sheet.told.notices.len(), sheet.resources.len()), (1, 1));
}

#[test]
fn a_heading_cut_between_comments_is_whole_again() {
    let first = "Ran Plan for 2 projects:\n\n### 1. project: `rede` dir: `rede` workspace: `default`\n```diff\n  # aws_x.a will be created\n\nPlan: 1 to add, 0 to change, 0 to destroy.\n```\n\n### 2. project: `fi\n```\n</details>\n<br>\n\n**Warning**: Output length greater than max comment size. Continued in next comment.";
    let second = "Continued plan output from previous comment.\n<details><summary>Show Output</summary>\n\n```diff\nla` dir: `fila` workspace: `default`\n```diff\n  # aws_x.b will be destroyed\n\nPlan: 0 to add, 0 to change, 1 to destroy.\n```\n";
    let sheets = read_all(&[(first, AT), (second, AT)]);
    let read: Vec<_> = sheets
        .projects
        .iter()
        .map(|p| (p.id.as_str(), p.resources.len(), p.told.odd))
        .collect();
    assert_eq!(read, [("rede", 1, false), ("fila", 1, false)]);
    assert_eq!(sheets.missing, 0);
    // Another one's comment in the middle: the rest is not taken, and is said.
    let sheets = read_all(&[(first, AT), ("Ran Apply for x", AT), (second, AT)]);
    assert_eq!((sheets.projects.len(), sheets.missing), (1, 1));
}

#[test]
fn projects_past_the_limit_are_counted() {
    let all: String = (0..MAX_PROJECTS + 3)
        .map(|n| format!("### {n}. project: `p{n}` dir: `p{n}` workspace: `default`\n```\nNo changes.\n```\n"))
        .collect();
    let body = format!(
        "Ran Plan for {} projects:\n\n{all}### Plan Summary\n",
        MAX_PROJECTS + 3
    );
    let sheets = read_all(&[(&body, AT)]);
    assert_eq!((sheets.projects.len(), sheets.missing), (MAX_PROJECTS, 3));
}

#[test]
fn a_reformatted_policy_does_not_end_the_resource() {
    let sheet = changed("      ~ policy = jsonencode( # whitespace changes\n            {\n                Version = \"1\"\n            }\n        )\n      ~ protegido = true -> false");
    assert_eq!(field(&sheet.resources[0], "protegido").after, text("false"));
}

#[test]
fn a_list_in_a_text_is_not_taken_for_what_goes() {
    let sheet = changed("      + novo  = <<-EOT\n            hosts:\n              - a.loja\n        EOT\n      ~ velho = <<-EOT\n            hosts:\n              - a.loja\n          -   - b.loja\n          +   - c.loja\n        EOT\n      ~ json  = jsonencode(\n          ~ {\n              + texto = <<-EOT\n                    - d.loja\n                EOT\n            }\n        )");
    let of = |name: &str| field(&sheet.resources[0], name).diff.clone();
    assert_eq!(of("novo"), ["+hosts:", "+  - a.loja"]);
    assert_eq!(
        of("velho"),
        [" hosts:", "   - a.loja", "-  - b.loja", "+  - c.loja"]
    );
    assert!(of("json")
        .iter()
        .any(|l| l.starts_with('+') && l.ends_with("- d.loja")));
}

#[test]
fn a_block_without_readable_fields_is_still_told() {
    let sheet = changed("      ~ ambiente {\n          # At least one attribute in this block is (or was) sensitive,\n          # so its contents will not be displayed.\n        }\n      + rede { # forces replacement\n          + id = (known after apply)\n        }\n      - vazio {}");
    let resource = &sheet.resources[0];
    assert_eq!(field(resource, "ambiente").after, Some(Shown::Hidden));
    assert!(field(resource, "rede").forces);
    assert_eq!(resource.fields.len(), 3);
}

#[test]
fn a_policy_known_later_is_not_told_as_gone() {
    let sheet = changed("      ~ policy = jsonencode(\n            {\n              - Version = \"1\"\n            }\n        ) -> (known after apply)");
    let policy = field(&sheet.resources[0], "policy");
    assert!(!policy.diff.is_empty());
    assert_eq!(policy.after, Some(Shown::Later));
}

#[test]
fn every_way_to_say_replaced_is_read() {
    let block = |name: &str| {
        format!("-/+ resource \"aws_x\" \"{name}\" {{\n      ~ a = 1 -> 2 # forces replacement\n    }}\n\n")
    };
    let sheet = one(&format!("  # aws_x.a will be replaced due to changes in replace_triggered_by\n{}  # aws_x.b is tainted, so must be replaced\n{}  # aws_x.c must be replaced\n  # (imported from \"id\")\n  # Warning: this will destroy the imported resource\n{}Plan: 1 to import, 3 to add, 0 to change, 3 to destroy.", block("a"), block("b"), block("c")));
    assert!(!sheet.told.odd);
    let names: Vec<&str> = sheet.resources.iter().map(|r| r.address.as_str()).collect();
    assert_eq!(names, ["aws_x.a", "aws_x.b", "aws_x.c"]);
    assert!(sheet
        .resources
        .iter()
        .all(|r| r.op == Act::Replace && r.fields.len() == 1));
    let why = sheet.resources[2].why.as_deref().unwrap();
    assert!(why.contains("imported from") && why.contains("will destroy"));
}

#[test]
fn a_value_too_long_says_that_it_was_cut() {
    let applied = format!("Ran Apply for project: `rede` dir: `rede` workspace: `default`\n```diff\nOutputs:\n\nlongo = \"{}\"\ncurto = \"a\"\n```", "a".repeat(MAX_VALUE_CHARS + 1));
    let planned =
        "Ran Plan for project: `rede` dir: `rede` workspace: `default`\n```\nNo changes.\n```";
    let sheets = read_all(&[(planned, AT), (&applied, AT)]);
    let outputs = &sheets.projects[0].applied.as_ref().unwrap().outputs;
    assert_eq!(
        outputs.iter().map(|o| o.cut).collect::<Vec<_>>(),
        [true, false]
    );
}

#[test]
fn a_line_of_megabytes_is_read_in_no_time() {
    // Read whole by the search for credentials, it takes hours.
    let line = "_github_pat_".repeat(200_000);
    let sheet = changed(&format!("      ~ a = \"{line}\" -> \"b\""));
    assert_eq!(field(&sheet.resources[0], "a").after, text("\"b\""));
}
