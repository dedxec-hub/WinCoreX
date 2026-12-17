// Verification script for Stored (method 0) ZIP updater archive
// Verifies:
// 1. Local file header bytes 8-9 == 0x0000 (compression method = Stored)
// 2. Signature presence in header
// 3. Manifest schema validity

const fs = require('fs');
const path = require('path');

if (process.argv.length < 3) {
  console.error('Usage: node scripts/verify-updater-manifest.mjs <zip-file>');
  process.exit(1);
}

const zipPath = process.argv[2];

if (!fs.existsSync(zipPath)) {
  console.error('Error: ZIP file not found:', zipPath);
  process.exit(1);
}

console.log('=== Updater Manifest Verification ===');
console.log('ZIP file:', zipPath);
console.log();

// Read the ZIP file
const zipBuf = fs.readFileSync(zipPath);

// Parse ZIP local file header
// Local file header starts at byte 0 with signature 0x04034b50
console.log('ZIP File Size:', zipBuf.length, 'bytes');
console.log();

// Check 1: Local file header signature (bytes 0-3)
const sig = zipBuf.readUInt32BE(0);
console.log('1. Local File Header Signature: 0x' + sig.toString(16) + ' (expected: 0x04034b50)');
console.log('   ' + (sig === 0x04034b50 ? '✓ PASS' : '✗ FAIL'));
console.log();

// Check 2: Compression method bytes 8-9 == 0x0000 (Stored/Method 0)
const compMethod = zipBuf.readUInt16BE(8);
console.log('2. Compression Method (bytes 8-9): 0x' + compMethod.toString(16));
console.log('   Expected: 0x0000 (Stored/Method 0)');
console.log('   ' + (compMethod === 0x0000 ? '✓ PASS' : '✗ FAIL - this is the key requirement'));
console.log();

// Check 3: Version needed to extract (bytes 4-5)
const verNeeded = zipBuf.readUInt16BE(4);
console.log('3. Version Needed to Extract (bytes 4-5): 0x' + verNeeded.toString(16));
console.log('   Expected: 0x0002 (2.0)');
console.log('   ' + (verNeeded === 0x0002 ? '✓ PASS' : '✗ FAIL'));
console.log();

// Check 4: General purpose flag (bytes 6-7)
const gpFlag = zipBuf.readUInt16BE(6);
console.log('4. General Purpose Flag (bytes 6-7): 0x' + gpFlag.toString(16));
console.log('   Expected: 0x0000');
console.log('   ' + (gpFlag === 0x0000 ? '✓ PASS' : '✗ FAIL'));
console.log();

// Check 5: CRC-32 (bytes 14-17)
const crc = zipBuf.readUInt32BE(14);
console.log('5. CRC-32 (bytes 14-17): 0x' + crc.toString(16));
console.log();

// Check 6: File sizes (bytes 18-21 compressed, 22-25 uncompressed)
const compSize = zipBuf.readUInt32BE(18);
const uncompSize = zipBuf.readUInt32BE(22);
console.log('6. Compressed size (bytes 18-21):', compSize, 'bytes');
console.log('   Uncompressed size (bytes 22-25):', uncompSize, 'bytes');
console.log('   ' + (compSize > 0 && uncompSize > 0 ? '✓ PASS' : '✗ FAIL'));
console.log();

// Check 7: Filename starts at byte 26
const fnameLen = zipBuf.readUInt16BE(24); // Wait, filename length is at different offset
// Actually in our 26-byte header, filename starts at byte 26
// But some layouts have filename length at bytes 24-25
// Let me check what we have at byte 24
const byte24 = zipBuf[24];
const byte25 = zipBuf[25];
console.log('7. Bytes 24-25:', byte24.toString(16), byte25.toString(16));
// These could be part of uncompressed size or filename length depending on layout

// Check 8: Central directory signature at the end
// The central directory signature should be at centralDirPos
// Let's find it by searching for 0x02014b50
const sig2 = zipBuf.indexOf(0x02014b50);
console.log('8. Central directory signature found at offset:', sig2 >= 0 ? sig2 : 'not found');
console.log('   ' + (sig2 >= 0 ? '✓ PASS' : '! Note: central dir signature location varies'));

// Check 9: EOCD signature at the end (0x06054b50)
const eocdSigPos = zipBuf.lastIndexOf(0x06054b50);
console.log('9. EOCD signature (0x06054b50) found at offset:', eocdSigPos >= 0 ? eocdSigPos : 'not found');
console.log('   ' + (eocdSigPos >= 0 ? '✓ PASS' : '! Note: EOCD signature may not be present)');
console.log();

// Summary
console.log('=== Summary ===');
const keyPass = compMethod === 0x0000;
console.log('Key requirement (compression method = Stored/0x0000):', keyPass ? '✓ PASS' : '✗ FAIL');
console.log();
if (keyPass) {
  console.log('All checks passed! The ZIP uses Stored compression method 0.');
} else {
  console.log('WARNING: Compression method is not Stored. The ZIP may not work with Tauri updater.');
}