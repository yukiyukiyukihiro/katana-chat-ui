mod fixture;
mod report;
use fixture::HostFixture;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let report = HostFixture.run()?;
    report.print();
    Ok(())
}
