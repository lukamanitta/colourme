use crate::parser::ast::{Expr, TemplateExpr};
use crate::parser::functions::{
    builtin_b, builtin_blend, builtin_darken, builtin_g, builtin_h, builtin_hsv, builtin_invert,
    builtin_invert_brightness, builtin_lighten, builtin_multiply_brightness, builtin_r,
    builtin_random_select,
};
use colour_utils::Colour;
use std::collections::HashMap;
use toml::{Table, Value as TomlValue};

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Colour(Colour),
    Number(f32),
    String(String),
}

pub type FunctionPtr = fn(&[Value]) -> Result<Value, String>;

pub struct Evaluator<'a> {
    toml_table: &'a Table,
    functions: HashMap<&'static str, FunctionPtr>,
}

impl<'a> Evaluator<'a> {
    pub fn new(toml_table: &'a Table) -> Self {
        let mut functions: HashMap<&'static str, FunctionPtr> = HashMap::new();
        functions.insert("r", builtin_r);
        functions.insert("g", builtin_g);
        functions.insert("b", builtin_b);
        functions.insert("h", builtin_h);
        functions.insert("hsv", builtin_hsv);
        functions.insert("darken", builtin_darken);
        functions.insert("lighten", builtin_lighten);
        functions.insert("invert", builtin_invert);
        functions.insert("invert_brightness", builtin_invert_brightness);
        functions.insert("blend", builtin_blend);
        functions.insert("multiply_brightness", builtin_multiply_brightness);
        functions.insert("random_select", builtin_random_select);

        Self {
            toml_table,
            functions,
        }
    }

    /// Whether `path` resolves to a value in the scheme table.
    pub fn path_exists(&self, path: &[String]) -> bool {
        let mut current: Option<&TomlValue> = None;
        for part in path {
            current = match current {
                None => self.toml_table.get(part.as_str()),
                Some(TomlValue::Table(table)) => table.get(part.as_str()),
                Some(_) => return false,
            };
            if current.is_none() {
                return false;
            }
        }
        current.is_some()
    }

    pub fn evaluate(&self, template: &TemplateExpr) -> Result<String, String> {
        let result = self.evaluate_expr(&template.expr)?;

        match template.format {
            "hex" => match result {
                Value::String(s) => {
                    let colour = Colour::new(&s);
                    match colour {
                        Ok(c) => Ok(c.hex().to_string()),
                        Err(e) => Err(format!("Failed to parse '{}' as a colour: {}", s, e)),
                    }
                }
                Value::Colour(c) => Ok(c.hex().to_string()),
                Value::Number(_) => Err("Expected a hex value, got a number".to_string()),
            },
            "hexa" => match result {
                Value::String(s) => {
                    let colour = Colour::new(&s);
                    match colour {
                        Ok(c) => Ok(c.rgba().to_hex_string()),
                        Err(e) => Err(format!("Failed to parse '{}' as a colour: {}", s, e)),
                    }
                }
                Value::Colour(c) => Ok(c.rgba().to_hex_string()),
                Value::Number(_) => Err("Expected a hex value, got a number".to_string()),
            },
            "rgb" => match result {
                Value::String(s) => {
                    let colour = Colour::new(&s);
                    match colour {
                        Ok(c) => Ok(c.rgb().to_string()),
                        Err(e) => Err(format!("Failed to parse '{}' as a colour: {}", s, e)),
                    }
                }
                Value::Colour(c) => Ok(c.rgb().to_string()),
                Value::Number(_) => Err("Expected an rgb value, got a number".to_string()),
            },
            "rgba" => match result {
                Value::String(s) => {
                    let colour = Colour::new(&s);
                    match colour {
                        Ok(c) => Ok(c.rgba().to_string()),
                        Err(e) => Err(format!("Failed to parse '{}' as a colour: {}", s, e)),
                    }
                }
                Value::Colour(c) => Ok(c.rgba().to_string()),
                Value::Number(_) => Err("Expected an rgba value, got a number".to_string()),
            },
            "hsv" => match result {
                Value::String(s) => {
                    let colour = Colour::new(&s);
                    match colour {
                        Ok(c) => Ok(c.hsv().to_string()),
                        Err(e) => Err(format!("Failed to parse '{}' as a colour: {}", s, e)),
                    }
                }
                Value::Colour(c) => Ok(c.hsv().to_string()),
                Value::Number(_) => Err("Expected an hsv value, got a number".to_string()),
            },
            "str" => match result {
                Value::String(s) => Ok(s),
                // Should only ever be hex if we get a Value::Colour at this point
                Value::Colour(c) => Ok(c.hex().to_string()),
                Value::Number(n) => Ok(n.to_string()),
            },
            "num" => match result {
                Value::Number(n) => Ok(n.to_string()),
                Value::String(s) => s
                    .parse::<f32>()
                    .map_err(|_| format!("Failed to parse '{}' as a number", s))
                    .map(|n| n.to_string()),
                Value::Colour(c) => Err(format!("Cannot convert colour '{}' to a number", c.hex())),
            },
            _ => Err(format!("Unsupported format: {}", template.format)),
        }
    }

    fn evaluate_expr(&self, expr: &Expr) -> Result<Value, String> {
        match expr {
            Expr::Number(n_str) => {
                let parsed = n_str
                    .parse::<f32>()
                    .map_err(|_| format!("Failed to parse number: {}", n_str))?;
                Ok(Value::Number(parsed))
            }

            Expr::Hex(hex_str) => {
                let colour = Colour::new(hex_str)
                    .map_err(|e| format!("Failed to parse hex colour '{}': {}", hex_str, e))?;
                Ok(Value::Colour(colour))
            }

            Expr::Identifier(path_parts) => {
                let mut current_value: Option<&TomlValue> = None;
                for part in path_parts {
                    current_value = match current_value {
                        None => self.toml_table.get(*part),
                        Some(TomlValue::Table(table)) => table.get(*part),
                        Some(_) => return Err(format!("Invalid path: '{}' is not a table", part)),
                    };
                }

                match current_value {
                    Some(TomlValue::String(s)) => Ok(Value::String(s.clone())),
                    Some(TomlValue::Integer(i)) => Ok(Value::Number(*i as f32)),
                    Some(TomlValue::Float(f)) => Ok(Value::Number(*f as f32)),
                    Some(other) => Err(format!(
                        "Expected a string at the end of the path, got {:?}",
                        other
                    )),
                    None => Err(format!("Path not found in TOML: {:?}", path_parts)),
                }
            }

            Expr::Function { name, args } => {
                let mut evaluated_args = Vec::new();
                for arg in args {
                    evaluated_args.push(self.evaluate_expr(arg)?);
                }

                let func = self
                    .functions
                    .get(name)
                    .ok_or_else(|| format!("Undefined function: {}", name))?;

                func(&evaluated_args)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::ast::{Expr, TemplateExpr};
    use colour_utils::operations::darken;
    use colour_utils::operations::lighten;

    fn mock_toml() -> Table {
        let toml_str = r#"
            some_string = "Some String"
            some_int = 42
            some_float = 3.14

            [colors]
            primary = '#FF0000'
            background = '#222222'
            overlay = '#00000080'

            [theme]
            accent = '#00FF00'
        "#;

        toml_str
            .parse::<Table>()
            .expect("Failed to parse mock TOML")
    }

    #[test]
    fn test_evaluate_literal_hex() {
        let toml_data = mock_toml();
        let evaluator = Evaluator::new(&toml_data);

        // AST for: `hex:#AABBCC`
        let ast = TemplateExpr {
            format: "hex",
            expr: Expr::Hex("#AABBCC"),
        };

        let result = evaluator.evaluate(&ast).unwrap();

        // If your Colour struct automatically uppercases/lowercases, adjust this assertion!
        assert_eq!(result, "AABBCC");
    }

    #[test]
    fn test_evaluate_toml_identifier() {
        let toml_data = mock_toml();
        let evaluator = Evaluator::new(&toml_data);

        // AST for: `hex:colors.primary`
        let ast = TemplateExpr {
            format: "hex",
            expr: Expr::Identifier(vec!["colors", "primary"]),
        };

        let result = evaluator.evaluate(&ast).unwrap();
        assert_eq!(result, "FF0000"); // Matches the TOML mock
    }

    #[test]
    fn test_formatting_conversion_rgb() {
        let toml_data = mock_toml();
        let evaluator = Evaluator::new(&toml_data);

        // AST for: `rgb:colors.primary`
        let ast = TemplateExpr {
            format: "rgb",
            expr: Expr::Identifier(vec!["colors", "primary"]),
        };

        let result = evaluator.evaluate(&ast).unwrap();

        // #FF0000 is Pure Red.
        assert_eq!(result, "rgb(255, 0, 0)");
    }

    #[test]
    fn test_formatting_conversion_rgba() {
        let toml_data = mock_toml();
        let evaluator = Evaluator::new(&toml_data);

        // AST for: `rgb:colors.overlay`
        let ast = TemplateExpr {
            format: "rgba",
            expr: Expr::Identifier(vec!["colors", "overlay"]),
        };

        let result = evaluator.evaluate(&ast).unwrap();

        assert_eq!(result, "rgba(0, 0, 0, 0.5)");
    }

    #[test]
    fn test_evaluate_function() {
        let toml_data = mock_toml();
        let evaluator = Evaluator::new(&toml_data);

        // AST for: `hex:darken(colors.primary, 0.5)`
        let ast = TemplateExpr {
            format: "hex",
            expr: Expr::Function {
                name: "darken",
                args: vec![
                    Expr::Identifier(vec!["colors", "primary"]), // Evaluates to Color
                    Expr::Number("0.5"),                         // Evaluates to Number
                ],
            },
        };

        let result = evaluator.evaluate(&ast).unwrap();

        // You will need to change "#800000" to whatever EXACT hex code
        // your `darken` function mathematically produces when darkening #FF0000 by 0.5.
        assert_eq!(
            result,
            darken(&Colour::new("#FF0000").unwrap(), 0.5)
                .unwrap()
                .hex()
                .to_string()
        );
    }

    #[test]
    fn test_evaluate_random_select_function() {
        let toml_data = mock_toml();
        let evaluator = Evaluator::new(&toml_data);

        // AST for: `hex:random_select(colors.primary, colors.background, colors.overlay)`
        let ast = TemplateExpr {
            format: "hex",
            expr: Expr::Function {
                name: "random_select",
                args: vec![
                    Expr::Identifier(vec!["colors", "primary"]),
                    Expr::Identifier(vec!["colors", "background"]),
                    Expr::Identifier(vec!["colors", "overlay"]),
                ],
            },
        };

        let result = evaluator.evaluate(&ast).unwrap();

        // The result should be one of the three colours in the TOML.
        let valid_results = ["FF0000", "222222", "000000"];
        assert!(
            valid_results.contains(&result.as_str()),
            "Result '{}' is not one of the expected values",
            result
        );
    }

    #[test]
    fn test_evaluate_string_format() {
        let toml_data = mock_toml();
        let evaluator = Evaluator::new(&toml_data);

        // AST for: `str:some_string`
        let ast = TemplateExpr {
            format: "str",
            expr: Expr::Identifier(vec!["some_string"]),
        };

        let result = evaluator.evaluate(&ast).unwrap();
        assert_eq!(result, "Some String");
    }

    #[test]
    fn test_evaluate_number_format_int() {
        let toml_data = mock_toml();
        let evaluator = Evaluator::new(&toml_data);

        // AST for: `num:some_int`
        let ast = TemplateExpr {
            format: "num",
            expr: Expr::Identifier(vec!["some_int"]),
        };

        let result = evaluator.evaluate(&ast).unwrap();
        assert_eq!(result, "42");
    }

    #[test]
    fn test_evaluate_number_format_float() {
        let toml_data = mock_toml();
        let evaluator = Evaluator::new(&toml_data);

        // AST for: `num:some_float`
        let ast = TemplateExpr {
            format: "num",
            expr: Expr::Identifier(vec!["some_float"]),
        };

        let result = evaluator.evaluate(&ast).unwrap();
        assert_eq!(result, "3.14");
    }

    #[test]
    fn test_lighten_is_registered() {
        let toml_data = mock_toml();
        let evaluator = Evaluator::new(&toml_data);

        let ast = TemplateExpr {
            format: "hex",
            expr: Expr::Function {
                name: "lighten",
                args: vec![
                    Expr::Identifier(vec!["colors", "primary"]),
                    Expr::Number("0.5"),
                ],
            },
        };

        assert_eq!(
            evaluator.evaluate(&ast).unwrap(),
            lighten(&Colour::new("#FF0000").unwrap(), 0.5)
                .unwrap()
                .hex()
                .to_string()
        );
    }

    #[test]
    fn test_invert_is_registered() {
        let toml_data = mock_toml();
        let evaluator = Evaluator::new(&toml_data);

        let ast = TemplateExpr {
            format: "hex",
            expr: Expr::Function {
                name: "invert",
                args: vec![Expr::Identifier(vec!["colors", "primary"])],
            },
        };

        assert_eq!(evaluator.evaluate(&ast).unwrap(), "00ffff");
    }

    #[test]
    fn test_invert_brightness_is_registered() {
        let toml_data = mock_toml();
        let evaluator = Evaluator::new(&toml_data);

        let ast = TemplateExpr {
            format: "hex",
            expr: Expr::Function {
                name: "invert_brightness",
                args: vec![Expr::Identifier(vec!["colors", "primary"])],
            },
        };

        // #FF0000 has value 100, so inverting brightness yields black.
        assert_eq!(evaluator.evaluate(&ast).unwrap(), "000000");
    }

    // --- Error Handling Tests ---

    #[test]
    fn test_error_unknown_function() {
        let toml_data = mock_toml();
        let evaluator = Evaluator::new(&toml_data);

        // AST for: `hex:magic_spell(#FFFFFF)`
        let ast = TemplateExpr {
            format: "hex",
            expr: Expr::Function {
                name: "magic_spell", // This doesn't exist in the HashMap
                args: vec![Expr::Hex("#FFFFFF")],
            },
        };

        let result = evaluator.evaluate(&ast);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "Undefined function: magic_spell");
    }

    #[test]
    fn test_error_invalid_toml_path() {
        let toml_data = mock_toml();
        let evaluator = Evaluator::new(&toml_data);

        // AST for: `hex:colors.does_not_exist`
        let ast = TemplateExpr {
            format: "hex",
            expr: Expr::Identifier(vec!["colors", "does_not_exist"]),
        };

        let result = evaluator.evaluate(&ast);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            "Path not found in TOML: [\"colors\", \"does_not_exist\"]"
        );
    }
}
