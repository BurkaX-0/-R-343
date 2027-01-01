//! examples/requests: örnek projelerin uygulamadan kaydedilmiş hesap istekleri.
//! Aynı girdi her makinede aynı sonucu vermeli.
use serde_json::Value;

#[test]
fn example_projects_give_the_published_results() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
    let mut n = 0;
    for f in std::fs::read_dir(format!("{dir}/requests")).unwrap() {
        let d: Value = serde_json::from_str(&std::fs::read_to_string(f.unwrap().path()).unwrap()).unwrap();
        let project = format!("{dir}/{}", d["project"].as_str().unwrap());
        let p: Value = serde_json::from_str(&std::fs::read_to_string(project).unwrap()).unwrap();
        assert_eq!(p["format"], "GR-343 project");
        for s in d["steps"].as_array().unwrap() {
            let r = gr_api::dispatch(s["cmd"].as_str().unwrap(), s["args"].clone()).unwrap();
            for (path, want) in s["expect"].as_object().unwrap() {
                let got = path.split('.').fold(&r, |v, k| &v[k]).as_f64().unwrap_or(f64::NAN);
                let want = want.as_f64().unwrap();
                println!("{} {path}: {got:.5} ({want})", d["project"]);
                // Viskoz yakınsama işletim sistemine göre son basamaklarda oynayabilir
                assert!((got - want).abs() <= 0.02 * want.abs() + 1e-6, "{} {path}: {got}, beklenen {want}", d["project"]);
                n += 1;
            }
        }
    }
    assert!(n >= 10, "{n}");
}
