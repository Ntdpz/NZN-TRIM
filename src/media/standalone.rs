use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    sync::Arc,
};

use flate2::read::GzDecoder;

use super::Tools;

const FOOTER_SIZE: u64 = 24;
const MAGIC: &[u8; 8] = b"NZNTOOLS";

pub(super) fn unpack() -> io::Result<Tools> {
    unpack_from(File::open(std::env::current_exe()?)?)
}

fn unpack_from(mut archive: File) -> io::Result<Tools> {
    let footer_offset = archive.seek(SeekFrom::End(-(FOOTER_SIZE as i64)))?;
    let mut footer = [0; FOOTER_SIZE as usize];
    archive.read_exact(&mut footer)?;
    let [ffmpeg_len, ffprobe_len] =
        [0, 8].map(|offset| u64::from_le_bytes(footer[offset..offset + 8].try_into().unwrap()));
    let start = footer_offset
        .checked_sub(ffprobe_len)
        .and_then(|offset| offset.checked_sub(ffmpeg_len));
    let start = start
        .filter(|start| *start > 0 && ffmpeg_len > 0 && ffprobe_len > 0 && &footer[16..] == MAGIC)
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "Missing embedded media tools.")
        })?;

    let temporary = tempfile::Builder::new()
        .prefix("nzn-trim-tools-")
        .tempdir()?;
    let mut tools = Tools::from_directory(temporary.path());
    for (path, offset, len) in [
        (&tools.ffmpeg, start, ffmpeg_len),
        (&tools.ffprobe, start + ffmpeg_len, ffprobe_len),
    ] {
        archive.seek(SeekFrom::Start(offset))?;
        let mut destination = File::create_new(path)?;
        io::copy(
            &mut GzDecoder::new((&mut archive).take(len)),
            &mut destination,
        )?;
    }
    tools._temporary = Some(Arc::new(temporary));
    Ok(tools)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use std::{fs, io::Write};

    #[test]
    fn extracts_both_payloads_and_cleans_up_when_the_last_handle_closes() {
        let mut archive = tempfile::tempfile().unwrap();
        archive.write_all(b"app").unwrap();
        let mut lengths = Vec::new();
        for fixture in [b"FFmpeg".as_slice(), b"FFprobe".as_slice()] {
            let start = archive.stream_position().unwrap();
            let mut compressed = GzEncoder::new(&mut archive, Compression::fast());
            compressed.write_all(fixture).unwrap();
            let end = compressed.finish().unwrap().stream_position().unwrap();
            lengths.extend_from_slice(&(end - start).to_le_bytes());
        }
        archive.write_all(&lengths).unwrap();
        archive.write_all(MAGIC).unwrap();
        let tools = unpack_from(archive).unwrap();
        let handle = tools.clone();
        let directory = tools.ffmpeg.parent().unwrap().to_owned();
        assert_eq!(fs::read(&tools.ffmpeg).unwrap(), b"FFmpeg");
        assert_eq!(fs::read(&tools.ffprobe).unwrap(), b"FFprobe");
        drop(tools);
        assert!(directory.is_dir());
        drop(handle);
        assert!(!directory.exists());
    }
}
