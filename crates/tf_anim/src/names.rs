//! Recognises humanoid bone names from common tools (Unity, Mixamo, Blender,
//! Unreal), so ready-made poses and clips work on imported skeletons too.

/// Unity `HumanBodyBones` names this editor knows about.
pub const HUMAN_BONES: &[&str] = &[
    "Hips",
    "Spine",
    "Chest",
    "UpperChest",
    "Neck",
    "Head",
    "LeftShoulder",
    "LeftUpperArm",
    "LeftLowerArm",
    "LeftHand",
    "RightShoulder",
    "RightUpperArm",
    "RightLowerArm",
    "RightHand",
    "LeftUpperLeg",
    "LeftLowerLeg",
    "LeftFoot",
    "LeftToes",
    "RightUpperLeg",
    "RightLowerLeg",
    "RightFoot",
    "RightToes",
];

/// The Unity humanoid name for a bone name from any common tool, or None.
///
/// `"mixamorig:LeftForeArm"`, `"forearm.L"` and `"lowerarm_l"` all give
/// `Some("LeftLowerArm")`.
pub fn humanoid_name(name: &str) -> Option<&'static str> {
    let short = name.rsplit([':', '|']).next().unwrap_or(name);
    if let Some(&exact) = HUMAN_BONES.iter().find(|b| **b == short) {
        return Some(exact);
    }
    let (side, base) = split_side(short);
    let base: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    let part = match base.as_str() {
        "hips" | "pelvis" | "hip" if side.is_none() => "Hips",
        "spine" | "spine01" | "spine1" | "spine001" | "abdomen" => "Spine",
        "spine02" | "spine2" | "spine002" | "chest" => "Chest",
        "spine03" | "spine3" | "spine003" | "upperchest" => "UpperChest",
        "neck" | "neck01" | "neck1" => "Neck",
        "head" => "Head",
        "shoulder" | "clavicle" | "collar" => "Shoulder",
        "arm" | "upperarm" | "uparm" | "humerus" => "UpperArm",
        "forearm" | "lowerarm" | "elbow" => "LowerArm",
        "hand" | "wrist" => "Hand",
        "upleg" | "upperleg" | "thigh" | "femur" => "UpperLeg",
        "leg" | "lowerleg" | "calf" | "shin" | "knee" => "LowerLeg",
        "foot" | "ankle" => "Foot",
        "toebase" | "toe" | "toes" | "ball" => "Toes",
        _ => return None,
    };
    let full = match side {
        Some(s) => format!("{s}{part}"),
        None => part.to_string(),
    };
    HUMAN_BONES.iter().copied().find(|b| *b == full)
}

/// Pulls a left or right marker off a name: "LeftArm", "arm.L", "upperarm_l",
/// "L_arm", "Arm Left".
fn split_side(name: &str) -> (Option<&'static str>, &str) {
    let lower = name.to_ascii_lowercase();
    for (word, side) in [("left", "Left"), ("right", "Right")] {
        if let Some(rest) = lower.strip_prefix(word) {
            return (Some(side), &name[name.len() - rest.len()..]);
        }
        if lower.ends_with(word) {
            return (Some(side), &name[..name.len() - word.len()]);
        }
    }
    for sep in ['.', '_', ' ', '-'] {
        for (letter, side) in [('l', "Left"), ('r', "Right")] {
            let suffix = [sep, letter];
            let lower_chars: Vec<char> = lower.chars().collect();
            if lower_chars.len() > 2 && lower_chars[lower_chars.len() - 2..] == suffix {
                return (Some(side), &name[..name.len() - 2]);
            }
            if lower_chars.len() > 2 && lower_chars[..2] == [letter, sep] {
                return (Some(side), &name[2..]);
            }
        }
    }
    (None, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_common_tools() {
        assert_eq!(humanoid_name("mixamorig:LeftForeArm"), Some("LeftLowerArm"));
        assert_eq!(humanoid_name("mixamorig:RightUpLeg"), Some("RightUpperLeg"));
        assert_eq!(humanoid_name("mixamorig:Hips"), Some("Hips"));
        assert_eq!(humanoid_name("forearm.L"), Some("LeftLowerArm"));
        assert_eq!(humanoid_name("thigh.R"), Some("RightUpperLeg"));
        assert_eq!(humanoid_name("upperarm_l"), Some("LeftUpperArm"));
        assert_eq!(humanoid_name("calf_r"), Some("RightLowerLeg"));
        assert_eq!(humanoid_name("pelvis"), Some("Hips"));
        assert_eq!(humanoid_name("LeftToes"), Some("LeftToes"));
        assert_eq!(humanoid_name("Armature|head"), Some("Head"));
    }

    #[test]
    fn ignores_unknown_names() {
        assert_eq!(humanoid_name("Tail3"), None);
        assert_eq!(humanoid_name("Bone.004"), None);
        assert_eq!(humanoid_name("Wing_L"), None);
    }
}
