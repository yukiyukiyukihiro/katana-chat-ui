use std::{env, ffi::OsString, fs, path::PathBuf};

use katana_chat_ui::ChatUiSurface;

const DEFAULT_VIEWPORT: (u32, u32) = (1280, 900);
const MIN_VIEWPORT: (u32, u32) = (320, 240);
const MAX_DIMENSION: u32 = 4096;

pub struct Fixture {
    pub surface: ChatUiSurface,
    pub width: u32,
    pub height: u32,
}

impl Fixture {
    pub fn dimension(arg: OsString, minimum: u32) -> Result<u32, String> {
        let value = arg
            .to_string_lossy()
            .parse::<u32>()
            .map_err(|e| e.to_string())?;
        (minimum..=MAX_DIMENSION)
            .contains(&value)
            .then_some(value)
            .ok_or_else(|| format!("dimension outside {minimum}..={MAX_DIMENSION}"))
    }

    pub fn load_from_args(host: &str) -> Result<Option<Self>, String> {
        let Some((path, (width, height))) = parse(env::args_os().skip(1), host)? else {
            return Ok(None);
        };
        let path = path.canonicalize().map_err(|error| error.to_string())?;
        let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
        let surface = serde_json::from_str(&source).map_err(|error| error.to_string())?;
        Ok(Some(Self {
            surface,
            width,
            height,
        }))
    }
}

type FixtureRequest = (PathBuf, (u32, u32));

fn parse(
    mut args: impl Iterator<Item = OsString>,
    host: &str,
) -> Result<Option<FixtureRequest>, String> {
    let usage =
        || format!("usage: {host} --kcu-surface <absolute JSON> [--kcu-viewport <width> <height>]");
    let Some(flag) = args.next() else {
        return Ok(None);
    };
    let path = PathBuf::from(args.next().ok_or_else(usage)?);
    if flag != "--kcu-surface" || !path.is_absolute() {
        return Err(usage());
    }
    let dimensions = match args.next() {
        None => DEFAULT_VIEWPORT,
        Some(flag) if flag == "--kcu-viewport" => (
            Fixture::dimension(args.next().ok_or_else(usage)?, MIN_VIEWPORT.0)
                .map_err(|_| usage())?,
            Fixture::dimension(args.next().ok_or_else(usage)?, MIN_VIEWPORT.1)
                .map_err(|_| usage())?,
        ),
        Some(_) => return Err(usage()),
    };
    if args.next().is_some() {
        return Err(usage());
    }
    Ok(Some((path, dimensions)))
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_VIEWPORT, parse};

    #[test]
    fn optional_viewport_requires_both_dimensions_and_an_absolute_fixture() -> Result<(), String> {
        let path = std::env::temp_dir().join("view.json");
        let args = [
            std::ffi::OsString::from("--kcu-surface"),
            path.clone().into_os_string(),
        ];
        assert_eq!(parse(std::iter::empty(), "test")?, None);
        assert_eq!(
            parse(args.clone().into_iter(), "test")?,
            Some((path.clone(), DEFAULT_VIEWPORT))
        );
        let extra = ["--kcu-viewport", "320", "240"].map(Into::into);
        assert_eq!(
            parse(args.into_iter().chain(extra), "test")?,
            Some((path, (320, 240)))
        );
        assert!(
            parse(
                ["--kcu-surface", "view.json"].map(Into::into).into_iter(),
                "test"
            )
            .is_err()
        );
        Ok(())
    }
    #[test]
    fn viewport_rejects_incomplete_excess_and_out_of_range_arguments() {
        let args = [
            std::ffi::OsString::from("--kcu-surface"),
            std::env::temp_dir().join("view.json").into_os_string(),
        ];
        for bad in [
            "",
            "319 240",
            "320",
            "320 239",
            "4097 240",
            "320 240 1",
            "x y",
        ] {
            let more = std::iter::once("--kcu-viewport").chain(bad.split_whitespace());
            assert!(parse(args.clone().into_iter().chain(more.map(Into::into)), "test").is_err());
        }
    }
}
