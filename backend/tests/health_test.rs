#[cfg(test)]
mod tests {
    use interviewiq_backend::config::Settings;

    #[test]
    fn settings_load_defaults() {
        let settings = Settings::from_env().expect("Settings should load with defaults");
        assert_eq!(settings.app_name, "InterviewIQ");
        assert!(!settings.bind_address().is_empty());
    }
}
