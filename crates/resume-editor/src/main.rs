use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use resume_core::{templates, Photo, Resume};
use resume_editor::{default_data_dir, mcp, server, store, Store};

#[derive(Parser)]
#[command(name = "resume-editor", version, about = "Edit your resume locally and export it to PDF")]
struct Cli {
    /// Where resumes are stored (default: your OS data directory).
    #[arg(long, global = true, env = "RESUME_EDITOR_DATA")]
    data_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Start the web editor (the default command).
    Serve {
        #[arg(long, default_value = "127.0.0.1")]
        host: IpAddr,
        #[arg(short, long, default_value_t = 4321)]
        port: u16,
        /// Don't open the browser automatically.
        #[arg(long)]
        no_open: bool,
    },
    /// Render a resume JSON file without touching the data directory.
    Render {
        input: PathBuf,
        /// Output file; defaults to the input name with the format's extension.
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(short, long, value_enum, default_value_t = Format::Pdf)]
        format: Format,
        /// Override the template stored in the file.
        #[arg(short, long)]
        template: Option<String>,
        /// Profile photo to embed.
        #[arg(long)]
        photo: Option<PathBuf>,
        /// PNG resolution in pixels per point (2.0 ≈ 144 dpi).
        #[arg(long, default_value_t = 2.0)]
        scale: f32,
    },
    /// Export a stored resume to PDF.
    Export {
        id: String,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Import a resume JSON file into the data directory.
    Import {
        input: PathBuf,
        #[arg(long)]
        photo: Option<PathBuf>,
    },
    /// List stored resumes.
    List,
    /// List available templates.
    Templates,
    /// Run an MCP server on stdin/stdout so AI assistants can manage resumes.
    Mcp,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Pdf,
    Png,
    Svg,
}

fn main() -> Result<()> {
    // Logs go to stderr: in `mcp` mode stdout carries the protocol.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "resume_editor=info,tower_http=warn".into()),
        )
        .init();

    let cli = Cli::parse();
    let data_dir = || -> Result<Store> {
        let dir = match &cli.data_dir {
            Some(dir) => dir.clone(),
            None => default_data_dir()?,
        };
        Store::open(dir)
    };

    match cli.command.as_ref().unwrap_or(&Command::Serve {
        host: [127, 0, 0, 1].into(),
        port: 4321,
        no_open: false,
    }) {
        Command::Serve { host, port, no_open } => {
            let store = data_dir()?;
            tokio::runtime::Runtime::new()?.block_on(server::serve(
                store,
                SocketAddr::new(*host, *port),
                !no_open,
            ))
        }
        Command::Render { input, output, format, template, photo, scale } => {
            let mut resume = read_resume(input)?;
            if let Some(t) = template {
                if !templates::exists(t) {
                    bail!("unknown template `{t}` (see `resume-editor templates`)");
                }
                resume.template = t.clone();
            }
            resume.normalize();
            let photo = photo.as_deref().map(read_photo).transpose()?;
            let doc = resume_core::compile(&resume, photo.as_ref())?;
            let ext = match format {
                Format::Pdf => "pdf",
                Format::Png => "png",
                Format::Svg => "svg",
            };
            let output = output.clone().unwrap_or_else(|| input.with_extension(ext));
            match format {
                Format::Pdf => std::fs::write(&output, doc.pdf()?)?,
                Format::Png => write_pages(&output, doc.png_pages(*scale)?)?,
                Format::Svg => write_pages(&output, doc.svg_pages().into_iter().map(String::into_bytes).collect())?,
            }
            println!("Wrote {} ({} page(s))", output.display(), doc.page_count());
            Ok(())
        }
        Command::Export { id, output } => {
            let store = data_dir()?;
            let (resume, pdf) = resume_editor::render_pdf(&store, id)?;
            let output = output
                .clone()
                .unwrap_or_else(|| PathBuf::from(format!("{}.pdf", resume_editor::file_stem(&resume))));
            std::fs::write(&output, pdf)?;
            println!("Wrote {}", output.display());
            Ok(())
        }
        Command::Import { input, photo } => {
            let store = data_dir()?;
            let resume = store.create(read_resume(input)?)?;
            if let Some(photo) = photo {
                let bytes = std::fs::read(photo).with_context(|| format!("reading {}", photo.display()))?;
                store.set_photo(&resume.id, &bytes)?;
            }
            println!("Imported \"{}\" as {}", resume.name, resume.id);
            Ok(())
        }
        Command::List => {
            let store = data_dir()?;
            for r in store.list()? {
                println!("{}  {:<32}  {}", r.id, r.name, r.updated_at);
            }
            Ok(())
        }
        Command::Templates => {
            for t in templates::TEMPLATES {
                println!("{:<10} {}", t.id, t.description);
            }
            Ok(())
        }
        Command::Mcp => mcp::run_stdio(data_dir()?),
    }
}

fn read_resume(path: &Path) -> Result<Resume> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

fn read_photo(path: &Path) -> Result<Photo> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let Some(ext) = store::sniff_image(&bytes) else {
        bail!("{} is not a JPEG, PNG, WebP or GIF image", path.display());
    };
    Ok(Photo { bytes, extension: ext.into() })
}

/// Single page → `output`; several pages → `output-1.ext`, `output-2.ext`...
fn write_pages(output: &Path, pages: Vec<Vec<u8>>) -> Result<()> {
    if pages.len() == 1 {
        std::fs::write(output, &pages[0])?;
        return Ok(());
    }
    let stem = output.file_stem().and_then(|s| s.to_str()).unwrap_or("page");
    let ext = output.extension().and_then(|s| s.to_str()).unwrap_or("");
    for (i, page) in pages.iter().enumerate() {
        std::fs::write(output.with_file_name(format!("{stem}-{}.{ext}", i + 1)), page)?;
    }
    Ok(())
}
