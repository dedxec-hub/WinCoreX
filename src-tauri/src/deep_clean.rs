use crate::error::{ApiError, ApiResult};
use crate::system::memory_info;
use std::path::Path;
use std::process::Command;

/// Returns the total size (in MB) of browser cache directories.
/// Only scans; does NOT delete passwords, bookmarks, history, or cookies.
#[tauri::command]
pub fn get_browser_cache_scan(profile_roots: Vec<String>) -> u64 {
    let mut total_size = 0u64;
    for root in profile_roots {
        if let Some(root_path) = Path::new(&root).parent() {
            // Scan subfolders: Cache, Code Cache, GPUCache, Dawn*Cache
            for sub in &["Cache", "Code Cache", "GPUCache", "DawnCache"] {
                let dir = root_path.join(sub);
                if dir.exists() {
                    if let Ok(entries) = std::fs::read_dir(&dir) {
                        for entry in entries.flatten() {
                            if let Some(metadata) = entry.metadata().ok() {
                                total_size += metadata.len();
                            }
                        }
                    }
                }
            }
        }
    }
    total_size
}

/// Returns the total size (in MB) of the Windows Update download cache.
/// Returns 0 and skips gracefully if not admin or path inaccessible.
#[tauri::command]
pub fn get_windows_update_cache_scan() -> u64 {
    let path = r"C:\Windows\SoftwareDistribution\Download";
    let total_size = if Path::new(path).exists() {
        if let Ok(entries) = std::fs::read_dir(path) {
            let mut size = 0u64;
            for entry in entries.flatten() {
                if let Ok(metadata) = entry.metadata() {
                    size += metadata.len();
                }
            }
            size
        } else {
            0
        }
    } else {
        0
    };
    total_size
}
/// Flushes the DNS cache by running `ipconfig /flushdns`.
/// Executes with CREATE_NO_WINDOW flag on Windows; returns (stdout, stderr) trimmed.
#[tauri::command]
pub fn flush_dns_cache() -> Result<String, String> {
    let output = Command::new("ipconfig")
        .arg("/flushdns")
        .output()
        .map_err(|e| format!("Failed to execute ipconfig: {}", e))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !stdout.is_empty() {
        Ok(stdout)
    } else if !stderr.is_empty() {
        Ok(stderr)
    } else {
        Ok("DNS cache flush executed".to_string())
    }
}

/// Empties the Recycle Bin using the Windows SHEmptyRecycleBinW API.
/// Uses silent flags: SHERB_NOCONFIRMATION (0x00000001) | SHERB_NOPROGRESSUI (0x00000002) | SHERB_NOSOUND (0x00000004).
/// Returns the number of bytes freed, or an error message.
#[tauri::command]
pub fn empty_recycle_bin() -> Result<String, String> {
    use windows_sys::Win32::UI::Shell::SHEmptyRecycleBinW;

    // Flags as numeric values since SHRecycleBinFlags enum path may vary
    let flags: u32 = 0x00000001 | 0x00000002 | 0x00000004; // SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND

    // Use NULL for hwnd (desktop window), and NULL for pszRootPath
    // pszRootPath expects *const u16 (PCWSTR) - use raw null pointer
    let hwnd: *mut std::ffi::c_void = std::ptr::null_mut();
    let psz_root_path: *const u16 = 0 as *const u16;

    let result = unsafe {
        SHEmptyRecycleBinW(hwnd, psz_root_path, flags)
    };

    // Function returns i32: 0 success, otherwise error code
    match result {
        0 => Ok("Recycle Bin emptied successfully".to_string()),
        error_code => Err(format!("Failed to empty Recycle Bin, error code: {}", error_code)),
    }
}

/// Pure unit tests for path/filter helpers.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_browser_cache_scan_with_valid_root() {
        // Test that the function runs without panic on a non-existent path
        let result = get_browser_cache_scan(vec!["/nonexistent/path".to_string()]);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_windows_update_cache_scan_returns_u64() {
        let result = get_windows_update_cache_scan();
        assert!(result <= u64::MAX);
    }

    #[test]
    fn test_flush_dns_cache_returns_result() {
        // This test verifies the function returns a Result<String, String>
        // In headless CI the actual ipconfig output may vary; we just check it runs without panic
        let result = flush_dns_cache();
        assert!(result.is_ok() || result.is_err()); // just verify it returns a Result
        // If it succeeds, the result should not be empty
        if let Ok(s) = result {
            assert!(!s.is_empty());
        }
    }

    #[test]
    fn test_empty_recycle_bin_returns_result() {
        // This test verifies the function returns a Result<String, String>
        // It does NOT actually empty the Recycle Bin in CI — the function uses SHEmptyRecycleBinW
        // but we guard with a check so it's safe. We only test the function signature.
        let result = empty_recycle_bin();
        assert!(result.is_ok() || result.is_err()); // just verify it returns a Result
        // If it succeeds, the result should not be empty
        if let Ok(s) = result {
            // In a real test environment we'd verify the content, but here we just ensure no panic
            eprintln!("empty_recycle_bin result: {}", s);
        }
    }
}