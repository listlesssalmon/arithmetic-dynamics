use adyn::{certificate::Certificate, generate};

#[test]
fn one_hundred_pairwise_nonconjugate_examples_per_supported_degree() {
    for degree in (3..=13).filter(|&d| d != 12) {
        let batch = generate::generate(degree, 100).unwrap();
        assert_eq!(batch.len(), 100);
        let mut last = None;
        for cert in batch {
            cert.verify().unwrap();
            let Certificate::Generated {
                max_abs_multiplier, ..
            } = cert
            else {
                unreachable!()
            };
            if let Some(x) = last {
                assert!(max_abs_multiplier > x);
            }
            last = Some(max_abs_multiplier);
        }
    }
    let error = generate::generate(12, 1).unwrap_err();
    assert!(error.contains("size 11"));
}
