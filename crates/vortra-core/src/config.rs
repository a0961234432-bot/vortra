use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

/// Two-tier engineering guardrail status (zero silent clamping).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum GuardrailStatus {
    Nominal,
    OutOfEnvelopeWarn,
    SingularityRejected,
}

/// Phase 0B/1B wing geometry specification in pure SI (`f64`).
/// Default values correspond to the de-identified `Aero-200 Trainer` baseline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct WingSmokeSpec {
    pub name: String,
    pub span_m: f64,
    pub root_chord_m: f64,
    pub tip_chord_m: f64,
    pub sweep_m: f64,
    pub dihedral_deg: f64,
    pub twist_deg: f64,
    pub thickness_ratio: f64,
    pub linear_deflection_m: f64,
    pub angular_deflection_rad: f64,
}

impl Default for WingSmokeSpec {
    fn default() -> Self {
        Self {
            name: "Aero-200 Trainer".to_string(),
            span_m: 2.0,
            root_chord_m: 0.28,
            tip_chord_m: 0.18,
            sweep_m: 0.06,
            dihedral_deg: 3.0,
            twist_deg: -2.0,
            thickness_ratio: 0.12,
            linear_deflection_m: 0.002,
            angular_deflection_rad: 0.35,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct ValidationOutcome {
    pub guardrail: GuardrailStatus,
    pub warnings: Vec<String>,
    pub planform_area_m2: f64,
    pub aspect_ratio: f64,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("SINGULARITY_REJECTED: {field} must be finite, got {value}")]
    NonFinite { field: &'static str, value: f64 },
    #[error("SINGULARITY_REJECTED: {field} out of valid domain ({rule}), got {value}")]
    Singularity {
        field: &'static str,
        rule: &'static str,
        value: f64,
    },
}

fn require_finite(field: &'static str, value: f64) -> Result<(), ConfigError> {
    if !value.is_finite() {
        return Err(ConfigError::NonFinite { field, value });
    }
    Ok(())
}

impl WingSmokeSpec {
    /// Trapezoidal reference wing planform area ($m^2$).
    pub fn planform_area_m2(&self) -> f64 {
        0.5 * (self.root_chord_m + self.tip_chord_m) * self.span_m
    }

    /// Wing aspect ratio ($b^2 / S$).
    pub fn aspect_ratio(&self) -> f64 {
        let s = self.planform_area_m2();
        (self.span_m * self.span_m) / s
    }

    /// Validate specification with hard singularity floor and soft nominal warnings.
    /// Never silently clamps out-of-envelope values.
    pub fn validate(&self) -> Result<ValidationOutcome, ConfigError> {
        require_finite("span_m", self.span_m)?;
        require_finite("root_chord_m", self.root_chord_m)?;
        require_finite("tip_chord_m", self.tip_chord_m)?;
        require_finite("sweep_m", self.sweep_m)?;
        require_finite("dihedral_deg", self.dihedral_deg)?;
        require_finite("twist_deg", self.twist_deg)?;
        require_finite("thickness_ratio", self.thickness_ratio)?;
        require_finite("linear_deflection_m", self.linear_deflection_m)?;
        require_finite("angular_deflection_rad", self.angular_deflection_rad)?;

        if self.span_m <= 0.0 {
            return Err(ConfigError::Singularity {
                field: "span_m",
                rule: "> 0.0",
                value: self.span_m,
            });
        }
        if self.root_chord_m <= 0.0 {
            return Err(ConfigError::Singularity {
                field: "root_chord_m",
                rule: "> 0.0",
                value: self.root_chord_m,
            });
        }
        if self.tip_chord_m <= 0.0 {
            return Err(ConfigError::Singularity {
                field: "tip_chord_m",
                rule: "> 0.0",
                value: self.tip_chord_m,
            });
        }
        if self.thickness_ratio <= 0.0 || self.thickness_ratio >= 0.45 {
            return Err(ConfigError::Singularity {
                field: "thickness_ratio",
                rule: "(0.0, 0.45)",
                value: self.thickness_ratio,
            });
        }
        if self.linear_deflection_m <= 0.0 {
            return Err(ConfigError::Singularity {
                field: "linear_deflection_m",
                rule: "> 0.0",
                value: self.linear_deflection_m,
            });
        }
        if self.angular_deflection_rad <= 0.0 {
            return Err(ConfigError::Singularity {
                field: "angular_deflection_rad",
                rule: "> 0.0",
                value: self.angular_deflection_rad,
            });
        }

        let planform_area_m2 = self.planform_area_m2();
        let aspect_ratio = self.aspect_ratio();
        if !planform_area_m2.is_finite() || !aspect_ratio.is_finite() || planform_area_m2 <= 0.0 {
            return Err(ConfigError::Singularity {
                field: "planform_area_m2",
                rule: "finite > 0.0",
                value: planform_area_m2,
            });
        }

        let mut warnings = Vec::new();
        if self.dihedral_deg.abs() > 15.0 {
            warnings.push(format!(
                "dihedral_deg ({:.2}) exceeds nominal ±15.0° envelope; exact value retained",
                self.dihedral_deg
            ));
        }
        if aspect_ratio > 25.0 {
            warnings.push(format!(
                "aspect_ratio ({:.2}) exceeds nominal 25.0 envelope; exact value retained",
                aspect_ratio
            ));
        }
        if self.twist_deg.abs() > 15.0 {
            warnings.push(format!(
                "twist_deg ({:.2}) exceeds nominal ±15.0° envelope; exact value retained",
                self.twist_deg
            ));
        }
        if self.thickness_ratio < 0.04 || self.thickness_ratio > 0.25 {
            warnings.push(format!(
                "thickness_ratio ({:.3}) outside nominal [0.04, 0.25] envelope; exact value retained",
                self.thickness_ratio
            ));
        }

        let guardrail = if warnings.is_empty() {
            GuardrailStatus::Nominal
        } else {
            GuardrailStatus::OutOfEnvelopeWarn
        };

        Ok(ValidationOutcome {
            guardrail,
            warnings,
            planform_area_m2,
            aspect_ratio,
        })
    }
}
