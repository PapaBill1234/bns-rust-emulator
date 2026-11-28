//! `DataReaderImpl.cpp` (lift file `datareaderimpl.cpp`): the load binders and the load worker of the data reader.
//!
//! The XML reader, the element reader, the loader def and the alias map are types of the table. The port gives
//! them as associated types of [`DrTable`].

/// PDB: `DrTable`. The load slots that the binders call.
pub trait DrTable {
    /// PDB: `XmlReader`.
    type XmlReader;
    /// PDB: `DrElReader`.
    type ElReader;
    /// PDB: `DrLoaderDef`.
    type LoaderDef;
    /// PDB: `DrAliasMap`.
    type AliasMap;

    /// PDB: `DrTable::PrepareLoadTable`.
    fn prepare_load_table(&mut self);
    /// PDB: `DrTable::LoadTable`.
    fn load_table(&mut self, input: &mut DrLoadInput<'_, Self>) -> bool;
    /// PDB: `DrTable::FinishLoadTable`.
    fn finish_load_table(&mut self, elreader: &Self::ElReader, loaderdef: &Self::LoaderDef);
    /// PDB: `DrTable::LoadTableMT_PreProc`.
    fn load_table_mt_pre_proc(&mut self, input: &mut DrLoadInput<'_, Self>) -> bool;
    /// PDB: `DrTable::LoadTableMT_PostProc`.
    fn load_table_mt_post_proc(&mut self, input: &mut DrLoadInput<'_, Self>) -> bool;
}

/// LIFT: the 4 arguments that each `LoadFuncBinder::Execute` passes on (xmlreader, elreader, loaderdef, aliasmap).
pub struct DrLoadInput<'a, T: DrTable + ?Sized> {
    /// PDB: `XmlReader const &`.
    pub xmlreader: &'a T::XmlReader,
    /// PDB: `DrElReader const &`.
    pub elreader: &'a T::ElReader,
    /// PDB: `DrLoaderDef const &`.
    pub loaderdef: &'a T::LoaderDef,
    /// PDB: `DrAliasMap &`.
    pub aliasmap: &'a mut T::AliasMap,
}

/// PDB: `DrDataReaderImpl::LoadFuncBinder`. One load step for a table.
pub trait LoadFuncBinder<T: DrTable> {
    /// PDB: `DrDataReaderImpl::LoadFuncBinder::Execute`.
    fn execute(&self, table: &mut T, input: &mut DrLoadInput<'_, T>) -> bool;
}

/// PDB: `LoadTableBinder`. The single thread load.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadTableBinder;

impl<T: DrTable> LoadFuncBinder<T> for LoadTableBinder {
    /// PDB: `LoadTableBinder::Execute` (GameDaemon 0x6ec450). Prepare, load, finish; it gives the load result.
    fn execute(&self, table: &mut T, input: &mut DrLoadInput<'_, T>) -> bool {
        table.prepare_load_table();
        let result = table.load_table(input);
        table.finish_load_table(input.elreader, input.loaderdef);
        result
    }
}

/// PDB: `LoadTableMT_PreProcBinder`. The first step of the multi thread load.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadTableMtPreProcBinder;

impl<T: DrTable> LoadFuncBinder<T> for LoadTableMtPreProcBinder {
    /// PDB: `LoadTableMT_PreProcBinder::Execute` (GameDaemon 0x6eba00).
    fn execute(&self, table: &mut T, input: &mut DrLoadInput<'_, T>) -> bool {
        table.load_table_mt_pre_proc(input)
    }
}

/// PDB: `LoadTableMT_PostProcBinder`. The last step of the multi thread load.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadTableMtPostProcBinder;

impl<T: DrTable> LoadFuncBinder<T> for LoadTableMtPostProcBinder {
    /// PDB: `LoadTableMT_PostProcBinder::Execute` (GameDaemon 0x6eba40).
    fn execute(&self, table: &mut T, input: &mut DrLoadInput<'_, T>) -> bool {
        table.load_table_mt_post_proc(input)
    }
}

/// LIFT: the argument block of `loadTableWorker` (0x6ebc90). The PDB gives no type; the fields follow the six
/// pointer reads of the body.
pub struct LoadTableWorkerArgs<'a, T: DrTable> {
    /// LIFT: `binder` (+0x00).
    pub binder: &'a dyn LoadFuncBinder<T>,
    /// LIFT: `table` (+0x08).
    pub table: &'a mut T,
    /// LIFT: `xmlreader`, `elreader`, `loaderdef` and `aliasmap` (+0x10 to +0x28).
    pub input: DrLoadInput<'a, T>,
}

/// PDB: `loadTableWorker` (GameDaemon 0x6ebc90). The thread body of one table load. It gives 1 on success.
pub fn load_table_worker<T: DrTable>(args: &mut LoadTableWorkerArgs<'_, T>) -> u32 {
    u32::from(args.binder.execute(args.table, &mut args.input))
}

/// PDB: `DrDataReaderImpl`. The data reader. The ported part has no state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrDataReaderImpl;

impl DrDataReaderImpl {
    /// PDB: `DrDataReaderImpl::DrDataReaderImpl` (GameDaemon 0x6ebfb0). The body is empty.
    pub fn new() -> Self {
        Self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Probe {
        calls: Vec<&'static str>,
        result: bool,
    }

    impl DrTable for Probe {
        type XmlReader = ();
        type ElReader = ();
        type LoaderDef = ();
        type AliasMap = Vec<&'static str>;

        fn prepare_load_table(&mut self) {
            self.calls.push("prepare");
        }
        fn load_table(&mut self, input: &mut DrLoadInput<'_, Self>) -> bool {
            self.calls.push("load");
            input.aliasmap.push("load");
            self.result
        }
        fn finish_load_table(&mut self, _: &(), _: &()) {
            self.calls.push("finish");
        }
        fn load_table_mt_pre_proc(&mut self, _: &mut DrLoadInput<'_, Self>) -> bool {
            self.calls.push("pre");
            self.result
        }
        fn load_table_mt_post_proc(&mut self, _: &mut DrLoadInput<'_, Self>) -> bool {
            self.calls.push("post");
            self.result
        }
    }

    fn run(binder: &dyn LoadFuncBinder<Probe>, result: bool) -> (u32, Vec<&'static str>, Vec<&'static str>) {
        let mut table = Probe {
            result,
            ..Probe::default()
        };
        let mut alias = Vec::new();
        let mut args = LoadTableWorkerArgs {
            binder,
            table: &mut table,
            input: DrLoadInput {
                xmlreader: &(),
                elreader: &(),
                loaderdef: &(),
                aliasmap: &mut alias,
            },
        };
        let r = load_table_worker(&mut args);
        (r, table.calls, alias)
    }

    #[test]
    fn execute_load_table_order() {
        assert_eq!(
            run(&LoadTableBinder, true),
            (1, vec!["prepare", "load", "finish"], vec!["load"])
        );
        assert_eq!(
            run(&LoadTableBinder, false),
            (0, vec!["prepare", "load", "finish"], vec!["load"])
        );
    }

    #[test]
    fn execute_mt_pre_and_post() {
        assert_eq!(run(&LoadTableMtPreProcBinder, true), (1, vec!["pre"], vec![]));
        assert_eq!(run(&LoadTableMtPostProcBinder, false), (0, vec!["post"], vec![]));
    }

    #[test]
    fn new_no_state() {
        assert_eq!(DrDataReaderImpl::new(), DrDataReaderImpl);
    }
}
