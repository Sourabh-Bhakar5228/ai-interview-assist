use std::{
    io::{Cursor, Read},
    path::Path,
};

use uuid::Uuid;
use zip::ZipArchive;

use crate::{
    errors::{AppError, AppResult},
    models::ResumeFileType,
};

pub const MAX_RESUME_BYTES: usize = 5 * 1024 * 1024; // 5 MB

/// Validate file size, extension, and magic bytes for PDF or DOCX uploads.
pub fn validate_and_detect_file_type(filename: &str, bytes: &[u8]) -> AppResult<ResumeFileType> {
    if bytes.is_empty() {
        return Err(AppError::BadRequest("Uploaded resume file is empty".to_string()));
    }
    if bytes.len() > MAX_RESUME_BYTES {
        return Err(AppError::BadRequest(
            "Resume file exceeds 5 MB limit".to_string(),
        ));
    }

    let lower = filename.trim().to_lowercase();
    if lower.ends_with(".pdf") {
        if !bytes.starts_with(b"%PDF-") {
            return Err(AppError::BadRequest(
                "Invalid PDF file signature".to_string(),
            ));
        }
        Ok(ResumeFileType::Pdf)
    } else if lower.ends_with(".docx") {
        if !bytes.starts_with(b"PK\x03\x04") {
            return Err(AppError::BadRequest(
                "Invalid DOCX file signature".to_string(),
            ));
        }
        Ok(ResumeFileType::Docx)
    } else {
        Err(AppError::BadRequest(
            "Only PDF and DOCX resume files are supported".to_string(),
        ))
    }
}

/// Extract readable text from a validated PDF or DOCX file.
pub fn extract_text_from_resume(file_type: ResumeFileType, bytes: &[u8]) -> AppResult<String> {
    let text = match file_type {
        ResumeFileType::Docx => extract_docx_text(bytes)?,
        ResumeFileType::Pdf => extract_pdf_text(bytes),
    };

    let normalized = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    if normalized.len() < 10 {
        return Err(AppError::BadRequest(
            "Could not extract readable text from the uploaded resume".to_string(),
        ));
    }

    Ok(normalized)
}

fn extract_docx_text(bytes: &[u8]) -> AppResult<String> {
    let reader = Cursor::new(bytes);
    let mut archive = ZipArchive::new(reader)
        .map_err(|e| AppError::BadRequest(format!("Invalid DOCX archive: {e}")))?;

    let mut doc_xml = archive
        .by_name("word/document.xml")
        .map_err(|_| AppError::BadRequest("DOCX missing word/document.xml".to_string()))?;

    let mut xml_content = String::new();
    doc_xml
        .read_to_string(&mut xml_content)
        .map_err(|e| AppError::BadRequest(format!("Failed to read DOCX content: {e}")))?;

    Ok(strip_xml_tags(&xml_content))
}

fn strip_xml_tags(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len() / 2);
    let mut in_tag = false;
    for ch in xml.chars() {
        match ch {
            '<' => {
                in_tag = true;
                out.push(' ');
            }
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn extract_pdf_text(bytes: &[u8]) -> String {
    // Extract literal PDF text strings `(...)` when present, plus printable ASCII fallback.
    let raw = String::from_utf8_lossy(bytes);
    let mut extracted = String::new();
    let mut in_parens = false;
    let mut escaped = false;

    for ch in raw.chars() {
        if escaped {
            extracted.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_parens => escaped = true,
            '(' => in_parens = true,
            ')' if in_parens => {
                in_parens = false;
                extracted.push(' ');
            }
            _ if in_parens && (ch.is_ascii_graphic() || ch == ' ') => {
                extracted.push(ch);
            }
            _ => {}
        }
    }

    if extracted.split_whitespace().count() >= 5 {
        return extracted;
    }

    // Fallback for plain/uncompressed PDF text streams
    raw.chars()
        .map(|c| if c.is_ascii_graphic() || c == ' ' { c } else { ' ' })
        .collect()
}

/// Persist resume bytes in a private server-side directory using a UUID filename.
pub async fn store_private_resume(
    base_dir: &Path,
    user_id: &str,
    file_type: ResumeFileType,
    bytes: &[u8],
) -> AppResult<String> {
    let safe_uid: String = user_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if safe_uid.is_empty() {
        return Err(AppError::BadRequest("Invalid user identifier".to_string()));
    }

    let ext = match file_type {
        ResumeFileType::Pdf => "pdf",
        ResumeFileType::Docx => "docx",
    };

    let user_dir = base_dir.join(&safe_uid);
    tokio::fs::create_dir_all(&user_dir)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to create private resume dir: {e}")))?;

    let filename = format!("{}.{ext}", Uuid::new_v4());
    let full_path = user_dir.join(filename);
    tokio::fs::write(&full_path, bytes)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to store resume file: {e}")))?;

    Ok(full_path.to_string_lossy().to_string())
}
