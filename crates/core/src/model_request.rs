//! Initial editor test supports one centered rectangular solid, not a general CAD API.
use serde_json::Value;

#[derive(Clone, Debug)]
pub struct BoxSpec {
    pub dimensions: [f64; 3],
    pub name: String,
}

impl BoxSpec {
    pub fn from_request(params: &Value) -> Option<Self> {
        let object = params.as_object()?;
        if object.len() != 6 || params["operation"] != "new" {
            return None;
        }
        let dimensions = [params["length"].as_f64()?, params["width"].as_f64()?,
                          params["height"].as_f64()?];
        if dimensions.iter().any(|d| !d.is_finite() || *d <= 0.0 || *d > 100_000.0) {
            return None;
        }
        let name = params["body_name"].as_str()?;
        if name.trim().is_empty() || name.len() > 64 || !name.bytes().all(|b|
            b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b' ')) {
            return None;
        }
        let corner = params["corner"].as_array()?;
        if corner.len() != 3 || !corner.iter().zip(dimensions).all(|(value, dimension)|
            value.as_f64().is_some_and(|number| number.is_finite() && (number + dimension/2.0).abs() <= 1e-9)) {
            return None;
        }
        Some(Self { dimensions, name: name.into() })
    }

    pub fn volume(&self) -> f64 {
        self.dimensions.iter().product()
    }

    pub fn matches_measurement(&self, result: &Value) -> bool {
        let Some(bodies) = result["bodies"].as_array() else { return false; };
        if result["body_count"].as_u64() != Some(1) || bodies.len() != 1 {
            return false;
        }
        let body = &bodies[0];
        let near = |value: &Value, expected: f64| value.as_f64()
            .is_some_and(|actual| actual.is_finite() && (actual - expected).abs() <= 0.001);
        let point = |value: &Value, sign: f64| value.as_array().is_some_and(|values|
            values.len() == 3 && values.iter().zip(self.dimensions).all(|(v,d)| near(v,sign*d/2.0)));
        body["closed"] == true && body["name"].as_str() == Some(self.name.as_str())
            && near(&body["volume_mm3"], self.volume())
            && point(&body["bbox"]["min"],-1.0) && point(&body["bbox"]["max"],1.0)
    }
}

/// Validate the complete guest request before the CAD owner creates a document.
pub fn permitted(index: usize, command: &str, params: &Value) -> bool {
    match (index, command) {
        (0, "solid.box") => BoxSpec::from_request(params).is_some(),
        (1, "inspect.measure") => params.as_object().is_some_and(|v| v.is_empty()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn request(length: f64) -> Value {
        json!({"operation":"new","body_name":"TestBox","length":length,"width":30,"height":40,
               "corner":[-length/2.0,-15.0,-20.0]})
    }

    fn measured(length: f64) -> Value {
        json!({"body_count":1,"bodies":[{"name":"TestBox","closed":true,"volume_mm3":length*30.0*40.0,
            "bbox":{"min":[-length/2.0,-15.0,-20.0],"max":[length/2.0,15.0,20.0]}}]})
    }

    #[test]
    fn edited_dimensions_change_expected_geometry() {
        let first = BoxSpec::from_request(&request(20.0)).unwrap();
        let second = BoxSpec::from_request(&request(25.0)).unwrap();
        assert_eq!(first.volume(),24000.0);
        assert_eq!(second.volume(),30000.0);
        assert!(first.matches_measurement(&measured(20.0)));
        assert!(second.matches_measurement(&measured(25.0)));
        assert!(!first.matches_measurement(&measured(25.0)));
    }

    #[test]
    fn unapproved_parameters_are_refused() {
        for (key,value) in [("document",json!("original")),("targets",json!(["original"])),
            ("operation",json!("cut")),("corner",json!([0,0,0])),("length",json!("width*2")),
            ("width",json!(0)),("height",json!(-1)),("length",json!(100001)),
            ("body_name",json!("")),("body_name",json!("\ninvalid")),("body_name",json!("x".repeat(65)))] {
            let mut input = request(20.0);
            input[key] = value;
            assert!(BoxSpec::from_request(&input).is_none(),"{key}: {input}");
        }
    }

    #[test]
    fn measurement_checks_identity_bounds_volume_and_closed_body() {
        let spec = BoxSpec::from_request(&request(25.0)).unwrap();
        let mut wrong = measured(25.0);
        wrong["bodies"][0]["closed"] = json!(false);
        assert!(!spec.matches_measurement(&wrong));
        wrong = measured(25.0);
        wrong["bodies"][0]["name"] = json!("Other");
        assert!(!spec.matches_measurement(&wrong));
        wrong = measured(25.0);
        wrong["bodies"][0]["volume_mm3"] = json!(24000);
        assert!(!spec.matches_measurement(&wrong));
        wrong = measured(25.0);
        wrong["bodies"][0]["bbox"]["max"][2] = json!(21);
        assert!(!spec.matches_measurement(&wrong));
        wrong = measured(25.0);
        wrong["body_count"] = json!(2);
        assert!(!spec.matches_measurement(&wrong));
    }
    #[test]
    fn only_fixed_box_then_empty_measure_is_permitted() {
        let valid = json!({"operation":"new","body_name":"FixtureBody","length":20,"width":30,
                           "height":40,"corner":[-10,-15,-20]});
        assert!(permitted(0,"solid.box",&valid));
        assert!(permitted(1,"inspect.measure",&json!({})));
        assert!(!permitted(1,"solid.box",&valid));
        assert!(!permitted(0,"inspect.measure",&json!({})));
        for (key,value) in [("document",json!("original")),("targets",json!(["original"])),
            ("operation",json!("cut")),("corner",json!([0,0,0])),("length",json!(0))] {
            let mut invalid = valid.clone();
            invalid[key] = value;
            assert!(!permitted(0,"solid.box",&invalid), "{key}");
        }
        assert!(!permitted(0,"file.new",&json!({})));
        assert!(!permitted(1,"inspect.measure",&json!({"document":"original"})));
    }


}
