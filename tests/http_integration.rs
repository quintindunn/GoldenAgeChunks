use seedmap::web_api::{render_features_query, render_map_query, SUPPORTED_VERSIONS};

#[test]
fn web_version_selector_lists_every_supported_version() {
    let html = include_str!("../web/index.html");

    for version in SUPPORTED_VERSIONS {
        let option = format!("<option>{version}</option>");
        assert!(html.contains(&option), "web selector is missing {version}");
    }
}

fn json_number(body: &str, key: &str) -> u32 {
    let marker = format!("\"{key}\":");
    let start = body.find(&marker).expect("JSON key exists") + marker.len();
    body[start..]
        .split(|character: char| !character.is_ascii_digit())
        .next()
        .expect("JSON number exists")
        .parse()
        .expect("JSON number is valid")
}

#[test]
fn terrain_only_map_returns_sampled_radius_32_surface() {
    let body = render_map_query("seed=12345&x=0&z=0&radius=32&layers=&lod=16&feature_stride=16");
    assert_eq!(json_number(&body, "width"), 1024);
    assert_eq!(json_number(&body, "depth"), 1024);
    assert_eq!(json_number(&body, "sample_step"), 16);
    assert_eq!(json_number(&body, "sample_width"), 64);
    assert_eq!(json_number(&body, "sample_depth"), 64);
    assert!(body.ends_with("\"features\":[]}"));
}

#[test]
fn terrain_only_map_supports_a_wide_viewport_radius() {
    let body = render_map_query("seed=12345&x=0&z=0&radius=55&layers=&lod=16&feature_stride=16");
    assert_eq!(json_number(&body, "width"), 1760);
    assert_eq!(json_number(&body, "depth"), 1760);
    assert_eq!(json_number(&body, "sample_width"), 110);
    assert_eq!(json_number(&body, "sample_depth"), 110);
    assert!(body.ends_with("\"features\":[]}"));
}

#[test]
fn terrain_only_map_supports_prefetch_radius_beyond_previous_cap() {
    let body = render_map_query("seed=12345&x=0&z=0&radius=100&layers=&lod=16&feature_stride=16");
    assert_eq!(json_number(&body, "width"), 3200);
    assert_eq!(json_number(&body, "depth"), 3200);
    assert_eq!(json_number(&body, "sample_width"), 200);
    assert_eq!(json_number(&body, "sample_depth"), 200);
}

#[test]
fn each_overlay_is_accepted_by_the_sampled_web_path() {
    for layer in [
        "ores",
        "trees",
        "vegetation",
        "dungeons",
        "monoliths",
        "clay",
        "reeds",
        "pumpkins",
        "liquids",
    ] {
        let body = render_map_query(&format!(
            "seed=12345&x=0&z=0&radius=2&layers={layer}&lod=2&feature_stride=1"
        ));
        assert!(body.contains("\"sample_step\":2"), "layer {layer}");
        assert!(body.contains("\"features\":["), "layer {layer}");
    }
}

#[test]
fn pumpkin_overlay_returns_block_86_for_alpha_123() {
    let body = render_features_query(
        "version=a1.2.3&seed=5&x=0&z=0&radius=4&layers=pumpkins&feature_stride=1",
    );
    assert!(body.contains("\"features\":["));
    assert!(body.contains("\"layer\":\"pumpkins\""));
    assert!(body.contains("\"b\":86"));
}

#[test]
fn alpha_123_pumpkin_rng_matches_reported_world_coordinate() {
    let body = render_features_query(
        "version=a1.2.3&seed=3207526784079170073&x=-9&z=-194&radius=1&layers=pumpkins&feature_stride=1",
    );

    assert!(!body.contains("\"x\":-141,\"y\":67,\"z\":-3100,\"b\":86"));
    assert!(body.contains("\"x\":-140,\"y\":68,\"z\":-3095,\"b\":86"));
}

#[test]
fn every_supported_version_accepts_every_overlay_layer() {
    for version in SUPPORTED_VERSIONS {
        for layer in [
            "ores",
            "trees",
            "vegetation",
            "dungeons",
            "monoliths",
            "liquids",
            "clay",
            "reeds",
            "pumpkins",
        ] {
            let body = render_features_query(&format!(
                "version={version}&seed=12345&x=-1&z=-1&radius=1&layers={layer}&feature_stride=1"
            ));
            assert!(body.contains("\"features\":["), "{version} / {layer}");
            assert!(
                body.contains(&format!("\"layer\":\"{layer}\""))
                    || body.ends_with("\"features\":[]}"),
                "{version} / {layer} returned malformed or cross-layer data"
            );
        }
    }
}

#[test]
fn dungeon_overlay_is_not_decimated_by_terrain_lod() {
    let sampled =
        render_map_query("seed=12345&x=0&z=0&radius=2&layers=dungeons&lod=4&feature_stride=16");
    let exact = render_map_query("seed=12345&x=0&z=0&radius=2&layers=dungeons&lod=1");
    let sampled_features = sampled
        .split("\"features\":[")
        .nth(1)
        .expect("sampled feature array");
    let exact_features = exact
        .split("\"features\":[")
        .nth(1)
        .expect("exact feature array");
    assert_eq!(sampled_features, exact_features);
}

#[test]
fn exact_map_path_keeps_overlay_points_and_full_resolution() {
    let body = render_map_query("seed=12345&x=0&z=0&radius=1&layers=trees,vegetation&lod=1");
    assert_eq!(json_number(&body, "width"), 32);
    assert!(!body.contains("\"sample_step\""));
    assert!(body.contains("\"features\":["));
}

#[test]
fn row_major_map_packing_is_opt_in_for_the_web_client() {
    let default_body = render_map_query("seed=12345&x=0&z=0&radius=1&layers=&lod=1");
    assert!(!default_body.contains("\"cells_layout\":\"row-major\""));

    let row_major_body = render_map_query("seed=12345&x=0&z=0&radius=1&layers=&lod=1&pack=rows");
    assert!(row_major_body.contains("\"cells_layout\":\"row-major\""));
    assert_eq!(json_number(&row_major_body, "width"), 32);
    assert_eq!(json_number(&row_major_body, "depth"), 32);
    assert!(row_major_body.contains("\"cells_packed\":\""));
}

#[test]
fn mushroom_light_is_opt_in_and_only_runs_for_vegetation() {
    let mut found_difference = false;
    for seed in [-987654321, -1, 0, 1, 1234, 12345, 867664123] {
        let without_light = render_features_query(&format!(
            "version=a1.2.3&seed={seed}&x=0&z=0&radius=4&layers=vegetation&feature_stride=1"
        ));
        let with_light = render_features_query(&format!(
            "version=a1.2.3&seed={seed}&x=0&z=0&radius=4&layers=vegetation&feature_stride=1&mushroom_light=1"
        ));
        if with_light != without_light {
            found_difference = true;
            break;
        }
    }
    assert!(
        found_difference,
        "mushroom_light should affect a vegetation query"
    );

    let explicitly_disabled = render_features_query(
        "version=a1.2.3&seed=12345&x=0&z=0&radius=4&layers=vegetation&feature_stride=1&mushroom_light=0",
    );
    let default = render_features_query(
        "version=a1.2.3&seed=12345&x=0&z=0&radius=4&layers=vegetation&feature_stride=1",
    );
    assert_eq!(explicitly_disabled, default);

    let trees_without_light = render_features_query(
        "version=a1.2.3&seed=12345&x=1&z=-1&radius=1&layers=trees&feature_stride=1",
    );
    let trees_with_light = render_features_query(
        "version=a1.2.3&seed=12345&x=1&z=-1&radius=1&layers=trees&feature_stride=1&mushroom_light=1",
    );
    assert_eq!(trees_with_light, trees_without_light);
}

#[test]
fn monolith_overlay_finds_seed_1234_reference_location() {
    let features =
        render_features_query("version=a1.0.4&seed=1234&x=-629&z=-122&radius=1&layers=monoliths");
    assert!(features.contains("\"layer\":\"monoliths\""));

    let sampled_map = render_map_query(
        "version=a1.0.4&seed=1234&x=-629&z=-122&radius=1&layers=monoliths&lod=16&feature_stride=16",
    );
    assert!(sampled_map.contains("\"layer\":\"monoliths\""));
}

#[test]
fn sampled_feature_endpoint_returns_exact_dungeons() {
    let body =
        render_features_query("seed=12345&x=0&z=0&radius=32&layers=dungeons&feature_stride=16");
    assert!(body.contains("\"features\":[{\"layer\":\"dungeons\""));
    assert!(!body.contains("cells_packed"));
}

#[test]
fn a1011_version_adds_clay_and_reed_layers() {
    let clay = render_features_query(
        "version=a1.0.11&seed=12345&x=0&z=0&radius=8&layers=clay&feature_stride=1",
    );
    assert!(clay.contains("\"features\":["));
    assert!(clay.contains("\"layer\":\"clay\""));

    let reeds_a1011 = render_features_query(
        "version=a1.0.11&seed=0&x=0&z=0&radius=8&layers=reeds&feature_stride=1",
    );
    let reeds_a1012 = render_features_query(
        "version=a1.0.12&seed=0&x=0&z=0&radius=8&layers=reeds&feature_stride=1",
    );
    let reed_marker = "\"layer\":\"reeds\"";
    assert!(reeds_a1011.matches(reed_marker).count() > 0);
    assert!(reeds_a1012.matches(reed_marker).count() > 0);
    assert_eq!(reeds_a1012, reeds_a1011);

    let sampled_map = render_map_query(
        "version=a1.0.12&seed=0&x=0&z=0&radius=8&layers=reeds&lod=2&feature_stride=1",
    );
    assert!(sampled_map.matches(reed_marker).count() > 0);
}

#[test]
fn a1011_terrain_is_unchanged_but_population_is_not() {
    let a1010 = render_map_query(
        "version=a1.0.10&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    let a1011 = render_map_query(
        "version=a1.0.11&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    assert_eq!(a1011, a1010);

    let a1010_features = render_features_query(
        "version=a1.0.10&seed=12345&x=0&z=0&radius=8&layers=clay,reeds&feature_stride=1",
    );
    let a1011_features = render_features_query(
        "version=a1.0.11&seed=12345&x=0&z=0&radius=8&layers=clay,reeds&feature_stride=1",
    );
    assert_ne!(a1011_features, a1010_features);
}

#[test]
fn a105_version_is_selectable_and_keeps_verified_terrain_output() {
    assert_eq!(
        SUPPORTED_VERSIONS,
        [
            "a1.0.4",
            "a1.0.5",
            "a1.0.6",
            "a1.0.6_01",
            "a1.0.6_03",
            "a1.0.7",
            "a1.0.8_01",
            "a1.0.9",
            "a1.0.10",
            "a1.0.11",
            "a1.0.12",
            "a1.0.13",
            "a1.0.15",
            "a1.0.17_02",
            "a1.2.3",
            "a1.2.6"
        ]
    );
    let a104 = render_map_query(
        "version=a1.0.4&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    let a105 = render_map_query(
        "version=a1.0.5&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    assert_eq!(a105, a104);
}

#[test]
fn a105_version_is_selectable_for_feature_queries() {
    let a104 = render_features_query(
        "version=a1.0.4&seed=12345&x=0&z=0&radius=8&layers=dungeons&feature_stride=1",
    );
    let a105 = render_features_query(
        "version=a1.0.5&seed=12345&x=0&z=0&radius=8&layers=dungeons&feature_stride=1",
    );
    assert_eq!(a105, a104);
}

#[test]
fn a106_version_is_selectable_and_reuses_verified_terrain() {
    let a104 = render_map_query(
        "version=a1.0.4&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    let a106 = render_map_query(
        "version=a1.0.6&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    assert_eq!(a106, a104);
}

#[test]
fn a106_version_is_selectable_for_population_queries() {
    let body = render_features_query(
        "version=a1.0.6&seed=12345&x=0&z=0&radius=2&layers=trees,vegetation&feature_stride=1",
    );
    assert!(body.contains("\"features\":["));
}

#[test]
fn a10601_version_is_selectable_and_keeps_a106_generation() {
    assert_eq!(
        SUPPORTED_VERSIONS,
        [
            "a1.0.4",
            "a1.0.5",
            "a1.0.6",
            "a1.0.6_01",
            "a1.0.6_03",
            "a1.0.7",
            "a1.0.8_01",
            "a1.0.9",
            "a1.0.10",
            "a1.0.11",
            "a1.0.12",
            "a1.0.13",
            "a1.0.15",
            "a1.0.17_02",
            "a1.2.3",
            "a1.2.6"
        ]
    );
    let a106 = render_map_query(
        "version=a1.0.6&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    let a10601 = render_map_query(
        "version=a1.0.6_01&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    assert_eq!(a10601, a106);
}

#[test]
fn a10601_population_matches_a106() {
    let a106 = render_features_query(
        "version=a1.0.6&seed=12345&x=0&z=0&radius=8&layers=trees,vegetation&feature_stride=1",
    );
    let a10601 = render_features_query(
        "version=a1.0.6_01&seed=12345&x=0&z=0&radius=8&layers=trees,vegetation&feature_stride=1",
    );
    assert_eq!(a10601, a106);
}

#[test]
fn a10603_version_matches_a10601_generation() {
    let a10601 = render_map_query(
        "version=a1.0.6_01&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    let a10603 = render_map_query(
        "version=a1.0.6_03&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    assert_eq!(a10603, a10601);

    let a10601_features = render_features_query(
        "version=a1.0.6_01&seed=12345&x=0&z=0&radius=8&layers=trees,vegetation&feature_stride=1",
    );
    let a10603_features = render_features_query(
        "version=a1.0.6_03&seed=12345&x=0&z=0&radius=8&layers=trees,vegetation&feature_stride=1",
    );
    assert_eq!(a10603_features, a10601_features);
}

#[test]
fn a107_version_matches_a10603_generation() {
    let a10603 = render_map_query(
        "version=a1.0.6_03&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    let a107 = render_map_query(
        "version=a1.0.7&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    assert_eq!(a107, a10603);

    let a10603_features = render_features_query(
        "version=a1.0.6_03&seed=12345&x=0&z=0&radius=8&layers=trees,vegetation&feature_stride=1",
    );
    let a107_features = render_features_query(
        "version=a1.0.7&seed=12345&x=0&z=0&radius=8&layers=trees,vegetation&feature_stride=1",
    );
    assert_eq!(a107_features, a10603_features);
}

#[test]
fn a10801_version_matches_a107_generation() {
    let a107 = render_map_query(
        "version=a1.0.7&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    let a10801 = render_map_query(
        "version=a1.0.8_01&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    assert_eq!(a10801, a107);

    let a107_features = render_features_query(
        "version=a1.0.7&seed=12345&x=0&z=0&radius=8&layers=trees,vegetation&feature_stride=1",
    );
    let a10801_features = render_features_query(
        "version=a1.0.8_01&seed=12345&x=0&z=0&radius=8&layers=trees,vegetation&feature_stride=1",
    );
    assert_eq!(a10801_features, a107_features);
}

#[test]
fn a109_version_matches_a10801_generation() {
    let a10801 = render_map_query(
        "version=a1.0.8_01&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    let a109 = render_map_query(
        "version=a1.0.9&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    assert_eq!(a109, a10801);

    let a10801_features = render_features_query(
        "version=a1.0.8_01&seed=12345&x=0&z=0&radius=8&layers=trees,vegetation&feature_stride=1",
    );
    let a109_features = render_features_query(
        "version=a1.0.9&seed=12345&x=0&z=0&radius=8&layers=trees,vegetation&feature_stride=1",
    );
    assert_eq!(a109_features, a10801_features);
}

#[test]
fn a1010_version_matches_a109_generation() {
    let a109 = render_map_query(
        "version=a1.0.9&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    let a1010 = render_map_query(
        "version=a1.0.10&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    assert_eq!(a1010, a109);

    let a109_features = render_features_query(
        "version=a1.0.9&seed=12345&x=0&z=0&radius=8&layers=trees,vegetation&feature_stride=1",
    );
    let a1010_features = render_features_query(
        "version=a1.0.10&seed=12345&x=0&z=0&radius=8&layers=trees,vegetation&feature_stride=1",
    );
    assert_eq!(a1010_features, a109_features);
}

#[test]
fn a1012_version_matches_a1011_generation() {
    let a1011 = render_map_query(
        "version=a1.0.11&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    let a1012 = render_map_query(
        "version=a1.0.12&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    assert_eq!(a1012, a1011);

    let a1011_features = render_features_query(
        "version=a1.0.11&seed=12345&x=0&z=0&radius=8&layers=clay,reeds&feature_stride=1",
    );
    let a1012_features = render_features_query(
        "version=a1.0.12&seed=12345&x=0&z=0&radius=8&layers=clay,reeds&feature_stride=1",
    );
    assert_eq!(a1012_features, a1011_features);
}

#[test]
fn a1013_version_matches_a1012_generation() {
    for query in [
        "seed=0&x=0&z=0&snow=0&radius=2&layers=&lod=1",
        "seed=-1&x=1&z=-1&snow=1&radius=2&layers=&lod=4&feature_stride=4",
        "seed=987654321&x=-32&z=47&snow=0&radius=1&layers=&lod=2&feature_stride=2",
    ] {
        let a1012 = render_map_query(&format!("version=a1.0.12&{query}"));
        let a1013 = render_map_query(&format!("version=a1.0.13&{query}"));
        assert_eq!(a1013, a1012, "map query {query}");
    }

    for query in [
        "seed=0&x=0&z=0&radius=2&layers=ores,trees,vegetation,dungeons,liquids,clay,reeds&feature_stride=1",
        "seed=-1&x=-2&z=3&radius=2&layers=trees,vegetation,clay,reeds&feature_stride=1",
    ] {
        let a1012 = render_features_query(&format!("version=a1.0.12&{query}"));
        let a1013 = render_features_query(&format!("version=a1.0.13&{query}"));
        assert_eq!(a1013, a1012, "feature query {query}");
    }
}

#[test]
fn a1015_version_keeps_terrain_but_changes_population_rng_after_dungeons() {
    let a1013 = render_map_query(
        "version=a1.0.13&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    let a1015 = render_map_query(
        "version=a1.0.15&seed=12345&x=0&z=0&radius=2&layers=&lod=4&feature_stride=4",
    );
    assert_eq!(a1015, a1013);

    let a1013_features = render_features_query(
        "version=a1.0.13&seed=12345&x=0&z=0&radius=16&layers=trees,vegetation,clay,reeds&feature_stride=1",
    );
    let a1015_features = render_features_query(
        "version=a1.0.15&seed=12345&x=0&z=0&radius=16&layers=trees,vegetation,clay,reeds&feature_stride=1",
    );
    assert_ne!(a1015_features, a1013_features);

    let a1013_dungeons = render_features_query(
        "version=a1.0.13&seed=0&x=0&z=0&radius=32&layers=dungeons&feature_stride=1",
    );
    let a1015_dungeons = render_features_query(
        "version=a1.0.15&seed=0&x=0&z=0&radius=32&layers=dungeons&feature_stride=1",
    );
    assert_ne!(a1015_dungeons, a1013_dungeons);
}

#[test]
fn a1017_02_version_is_selectable_and_matches_a1015() {
    for query in [
        "seed=0&x=0&z=0&snow=0&radius=2&layers=&lod=1",
        "seed=-1&x=1&z=-1&snow=1&radius=2&layers=&lod=4&feature_stride=4",
        "seed=987654321&x=-32&z=47&snow=0&radius=1&layers=&lod=2&feature_stride=2",
    ] {
        let a1015 = render_map_query(&format!("version=a1.0.15&{query}"));
        let a1017_02 = render_map_query(&format!("version=a1.0.17_02&{query}"));
        assert_eq!(a1017_02, a1015, "map query {query}");
    }

    for query in [
        "seed=0&x=0&z=0&radius=2&layers=ores,trees,vegetation,dungeons,liquids,clay,reeds&feature_stride=1",
        "seed=-1&x=-2&z=3&radius=2&layers=trees,vegetation,clay,reeds&feature_stride=1",
    ] {
        let a1015 = render_features_query(&format!("version=a1.0.15&{query}"));
        let a1017_02 = render_features_query(&format!("version=a1.0.17_02&{query}"));
        assert_eq!(a1017_02, a1015, "feature query {query}");
    }
}
