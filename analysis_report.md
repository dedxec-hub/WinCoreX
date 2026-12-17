# WinCore X Lite v0.0.8 - Cleanup UI Freeze Investigation

## Problem Summary
**Issue:** When clicking "Temizle" (Clean) button in Cleanup page, the confirmation modal appears but buttons (Cancel/OK) don't work. After this, other menus become inaccessible, requiring Task Manager to close the app.

## Root Cause Analysis

### 1. ConfirmProvider.tsx - Promise Resolution Issue

**Problematic Code (lines 28-33):**
```javascript
const confirm = useCallback(async (options: ConfirmOptions): Promise<ConfirmResult> => {
    return new Promise((resolve) => {
      setConfirming(options);
      setResolveConfirm(resolve);
    });
  }, []);
```

**Issues Identified:**
- The Promise is created but has no guaranteed resolution path
- If `resolveConfirm` is null/undefined when button clicked, Promise never resolves
- No fallback if modal is dismissed without user interaction
- Empty dependency array `[]` means stale closures possible

### 2. runCleanup State Management Issue

**Problematic Code (CleanupPage.tsx lines 63-90):**
```javascript
const runCleanup = useCallback(async () => {
    if (selectedIds.length === 0) return;
    const confirmed = await confirm({...});
    if (!confirmed.confirmed) return;
    setIsCleaning(true);
    setError(null);
    try {
      const result = await api.runCleanup(selectedIds, backupEnabled, false);
      setCleanResult(result);
      setSelectedIds([]);
      success(...);
      await loadOptions();
    } catch (err) {
      setError(apiErr);
      toastError(...);
    } finally {
      setIsCleaning(false);  // <-- This might not execute if error occurs before try
    }
  }, [...dependencies]);
```

**Issues Identified:**
- If `api.runCleanup()` throws before entering try block, `setIsCleaning(false)` won't execute
- If `confirm` Promise never resolves, function hangs forever
- No error boundary for the entire operation

### 3. Modal Overlay Click Issue

**Problematic Code (ConfirmProvider.tsx lines 52-53):**
```javascript
<div className="fixed inset-0 bg-black/40 backdrop-blur-sm" onClick={handleCancel} />
```

**Potential Issue:**
- Click events on modal content might not propagate correctly
- Button onClick might be suppressed by overlay

### 4. Async/Await Flow Issue

The flow: `runCleanup` → `await confirm()` → if confirmed → `api.runCleanup()` → if success → UI update

If any step fails, the entire chain breaks.

## Recommended Fixes

### Fix 1: Improve ConfirmProvider.tsx

```javascript
const confirm = useCallback(async (options: ConfirmOptions): Promise<ConfirmResult> => {
    return new Promise<ConfirmResult>((resolve, reject) => {
      // Reject after 30 seconds if no user interaction
      const timeoutId = setTimeout(() => {
        reject(new Error("Confirmation timeout"));
        setConfirming(null);
        setResolveConfirm(null);
      }, 30000);
      
      setConfirming(options);
      setResolveConfirm((current) => {
        // Return a wrapped resolve that clears timeout
        return (value: ConfirmResult) => {
          clearTimeout(timeoutId);
          return resolve(value);
        };
      });
    });
  }, []);
```

### Fix 2: Improve runCleanup with Proper Error Handling

```javascript
const runCleanup = useCallback(async () => {
    if (selectedIds.length === 0) return;
    
    setError(null);
    
    const confirmed = await confirm({
      title: t("cleanup.confirm"),
      description: `${selectedIds.length} öğe temizlenecek. İşlem geri alınabayabilir.`,
      impact: backupEnabled ? "safe" : "attention",
      confirmLabel: t("common.ok"),
    });
    
    if (!confirmed.confirmed) {
      setIsCleaning(false);
      return;
    }
    
    try {
      setIsCleaning(true);
      const result = await api.runCleanup(selectedIds, backupEnabled, false);
      setCleanResult(result);
      setSelectedIds([]);
      success(
        t("cleanup.clean"),
        result.summary || `${formatBytes(result.freed_bytes)} kazanıldı · ${result.removed_files} dosya`,
      );
      await loadOptions();
    } catch (err) {
      const apiErr = (err as { message?: string })?.message ?? String(err);
      setError(apiErr);
      toastError(t("cleanup.clean"), apiErr);
    } finally {
      setIsCleaning(false);
    }
  }, [selectedIds, confirm, success, toastError, loadOptions, backupEnabled]);
```

### Fix 3: Add Modal Click Prevention

In ConfirmProvider.tsx, prevent button clicks from being suppressed:
```javascript
<div className="flex flex-row gap-2">
  <Button
    onClick={() => { handleConfirm(false); }}  // Explicit binding
    variant="ghost"
    stopPropagation={true}  // If Button component supports it
  >
    İptal
  </Button>
  <Button
    onClick={() => { handleConfirm(false); }}
    variant={confirming.risk === "critical" ? "danger" : "secondary"}
    stopPropagation={true}
  >
    {confirming.confirmLabel || "Tamam"}
  </Button>
</div>
```

### Fix 4: Add Timeout and Fallback

```javascript
useEffect(() => {
    let isMounted = true;
    
    return () => {
      isMounted = false;
    };
  }, []);
```

## Files to Modify

1. **`src/components/ConfirmProvider.tsx`** - Fix Promise resolution, add timeout
2. **`src/pages/CleanupPage.tsx`** - Reorder state updates, improve error handling

## Build Verification Needed

After fixes:
- `npm run build` - Must pass
- `cargo check --release` - Must pass with no new warnings
- NSIS build - Must produce installer

## Testing Plan (Manual)

After fixes, test:
1. Click "Temizle" → modal appears
2. Click "İptal" → modal closes, cleanup doesn't run
3. Click "Tamam" → cleanup starts, progress shown, result displayed
4. Click other menus → should work normally
5. Rapid clicks → shouldn't cause state corruption

## Status BEFORE Fixes
- ❌ Cleanup modal buttons don't work
- ❌ UI becomes unresponsive after failed cleanup
- ❌ Other menus inaccessible
- ❌ Requires Task Manager to close

## Status AFTER Fixes (Expected)
- ✅ Modal buttons work correctly
- ✅ Cleanup runs when confirmed
- ✅ UI remains responsive
- ✅ Other menus accessible
- ✅ Proper error handling