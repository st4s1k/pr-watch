use prw_dev::cmds::HELP;
use prw_dev::reader::holds::JOB_PAUSES;

#[test]
fn the_help_of_pause_and_resume_names_every_job_that_pauses() {
    for command in ["pause", "resume"] {
        let (_, args, _) = HELP.iter().find(|(name, _, _)| *name == command).unwrap();
        let named: Vec<&str> = args.split(['[', '|', ']']).collect();
        let missing: Vec<&str> = JOB_PAUSES
            .iter()
            .map(|(id, _)| *id)
            .filter(|id| !named.contains(id))
            .collect();
        assert_eq!(missing, Vec::<&str>::new(), "{command} {args}");
    }
}
