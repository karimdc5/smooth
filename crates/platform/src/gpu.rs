//! What the memory of the graphics card is used for.
use windows::core::*;
use windows::Win32::System::Performance::*;

/// How many bytes on the card each program has: its number, and the bytes.
pub fn users() -> Option<Vec<(u32, u64)>> {
    unsafe {
        let mut q = PDH_HQUERY::default();
        (PdhOpenQueryW(None, 0, &mut q) == 0).then_some(())?;
        let read = || {
            let mut c = PDH_HCOUNTER::default();
            (PdhAddEnglishCounterW(q, w!("\\GPU Process Memory(*)\\Dedicated Usage"), 0, &mut c) == 0).then_some(())?;
            (PdhCollectQueryData(q) == 0).then_some(())?;
            let (mut size, mut n) = (0u32, 0u32);
            (PdhGetFormattedCounterArrayW(c, PDH_FMT_LARGE, &mut size, &mut n, None) == PDH_MORE_DATA).then_some(())?;
            // The names are behind the items, in the same piece of memory, which has to be aligned for them.
            let mut b = vec![0u64; size.div_ceil(8) as usize];
            let at = b.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            (PdhGetFormattedCounterArrayW(c, PDH_FMT_LARGE, &mut size, &mut n, Some(at)) == 0).then_some(())?;
            let items = std::slice::from_raw_parts(at, n as usize);
            let one = |i: &PDH_FMT_COUNTERVALUE_ITEM_W| Some((pid(&i.szName.to_string().ok()?)?, i.FmtValue.Anonymous.largeValue.max(0) as u64));
            Some(items.iter().filter_map(one).collect())
        };
        let r = read();
        PdhCloseQuery(q);
        r
    }
}
/// `pid_1888_luid_0x00000000_0x0000F1A2_phys_0`
fn pid(name: &str) -> Option<u32> {
    name.strip_prefix("pid_")?.split('_').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whose_memory_it_is() {
        assert_eq!((pid("pid_1888_luid_0x0_0xF1A2_phys_0"), pid("luid_1")), (Some(1888), None));
    }
    #[test]
    #[ignore = "needs a graphics card"]
    fn a_real_card() {
        let mut all = users().unwrap();
        all.sort_by_key(|x| std::cmp::Reverse(x.1));
        for (p, n) in all.iter().take(6) {
            println!("{} MB {:?}", n >> 20, crate::util::process_path(*p));
        }
        assert!(!all.is_empty());
    }
}
