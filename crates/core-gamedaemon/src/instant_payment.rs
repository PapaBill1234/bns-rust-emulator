//! `InstantPaymentTran.cpp` (lift file `instantpaymenttran_cpp.cpp`): the abort step of an instant payment job and
//! the extra parameters of two sub jobs.

/// PDB: `InstantPaymentJob` (only the slots that the ported functions use).
pub trait InstantPaymentJob {
    /// PDB: `InstantPaymentJob::postFailProc` (virtual).
    fn post_fail_proc(&mut self);

    /// PDB: `InstantPaymentJob::tryAbortImpl` (GameDaemon 0x133900).
    ///
    /// The fail reason is not read. The job runs its fail step and the abort is always a success.
    fn try_abort_impl(&mut self, _fail_reason: i16) -> bool {
        self.post_fail_proc();
        true
    }
}

/// PDB: `ReservedPosForInstantPayment`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReservedPosForInstantPayment {
    /// PDB: `ReservedPosForInstantPayment::reservedCount`.
    pub reserved_count: i16,
    /// PDB: `ReservedPosForInstantPayment::posIdx`.
    pub pos_idx: [u16; 10],
}

/// PDB: `InstantPaymentTryBuyCollectionItemsParam::BuyItem`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuyItem {
    /// PDB: `BuyItem::chargeItem`.
    pub charge_item: u32,
    /// PDB: `BuyItem::closetGroupKey`.
    pub closet_group_key: u64,
    /// PDB: `BuyItem::collectionItemKey`.
    pub collection_item_key: u64,
}

/// PDB: `InstantPaymentTryBuyCollectionItemsParam`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InstantPaymentTryBuyCollectionItemsParam {
    /// PDB: `InstantPaymentTryBuyCollectionItemsParam::buyItemCount`.
    pub buy_item_count: i16,
    /// PDB: `InstantPaymentTryBuyCollectionItemsParam::buyItem`.
    pub buy_item: [BuyItem; 10],
    /// PDB: `InstantPaymentTryBuyCollectionItemsParam::reserved`.
    pub reserved: ReservedPosForInstantPayment,
}

/// PDB: `InstantPaymentBuyCollectionItemsSubJob` (only `_buyParam` and the tran id).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InstantPaymentBuyCollectionItemsSubJob {
    /// PDB: `InstantPaymentJob::_tran`. The id of the tran (`GetId`). `None` is a null pointer.
    pub tran: Option<u64>,
    /// PDB: `InstantPaymentBuyCollectionItemsSubJob::_buyParam`.
    pub buy_param: InstantPaymentTryBuyCollectionItemsParam,
}

impl InstantPaymentBuyCollectionItemsSubJob {
    /// PDB: `InstantPaymentBuyCollectionItemsSubJob::DataId` (GameDaemon 0x135f00).
    ///
    /// The charge item of one buy item, as an int.
    // LIFT: the C++ does not check the index. An index out of range gives 0.
    // PARITY: the C++ returns the unsigned charge item as `int` (a bit cast).
    pub fn data_id(&self, idx: i16) -> i32 {
        usize::try_from(idx)
            .ok()
            .and_then(|i| self.buy_param.buy_item.get(i))
            .map_or(0, |b| b.charge_item.cast_signed())
    }

    /// PDB: `InstantPaymentBuyCollectionItemsSubJob::setExtraParam` (GameDaemon 0x135e20).
    ///
    /// A null param logs an error. Else the param is copied.
    pub fn set_extra_param(&mut self, param: Option<&InstantPaymentTryBuyCollectionItemsParam>) {
        let Some(param) = param else {
            tracing::error!(
                "[instant-payment-tran], InstantPaymentBuyCollectionItemsSubJob, setExtraParam, null param, tran:{:#x}",
                self.tran.unwrap_or(0)
            );
            return;
        };
        self.buy_param = *param;
    }
}

/// PDB: `InstantPaymentTransformInfoParam`. `R` holds the fields after the first one.
///
/// LIFT: only the first field is typed. The ported function reads only it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InstantPaymentTransformInfoParam<R> {
    /// PDB: `InstantPaymentTransformInfoParam::mainIngredientRetryCostItemId` (+0).
    pub main_ingredient_retry_cost_item_id: i32,
    /// LIFT: the fields from `disposeOrderCount` to `transformResult`.
    pub rest: R,
}

/// PDB: `InstantPaymentGoodsInfoParam::GoodsInfo` (only `serviceType`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GoodsInfo {
    /// PDB: `GoodsInfo::serviceType`.
    pub service_type: u32,
}

/// PDB: `InstantPaymentTransformItemSubJob` (only the fields that `setExtraParam` writes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InstantPaymentTransformItemSubJob<R> {
    /// PDB: `InstantPaymentJob::_tran`. The id of the tran (`GetId`). `None` is a null pointer.
    pub tran: Option<u64>,
    /// PDB: `InstantPaymentJob::_goodsInfo.goods[0]`.
    pub goods0: GoodsInfo,
    /// PDB: `InstantPaymentTransformItemSubJob::_transformParam`.
    pub transform_param: InstantPaymentTransformInfoParam<R>,
}

impl<R: Copy> InstantPaymentTransformItemSubJob<R> {
    /// PDB: `InstantPaymentTransformItemSubJob::setExtraParam` (GameDaemon 0x1351e0).
    ///
    /// A null param logs an error. Else the param is copied, and the service type of the first goods takes the
    /// first dword of the param.
    pub fn set_extra_param(&mut self, param: Option<&InstantPaymentTransformInfoParam<R>>) {
        let Some(param) = param else {
            tracing::error!(
                "[instant-payment-tran], InstantPaymentTransformItemSubJob, setExtraParam, null param, tran:{:#x}",
                self.tran.unwrap_or(0)
            );
            return;
        };
        self.transform_param = *param;
        // ❓ The original stores the first dword of the param in the service type.
        self.goods0.service_type = param.main_ingredient_retry_cost_item_id.cast_unsigned();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Job(u32);

    impl InstantPaymentJob for Job {
        fn post_fail_proc(&mut self) {
            self.0 += 1;
        }
    }

    #[test]
    fn try_abort_runs_fail_proc() {
        let mut j = Job(0);
        assert!(j.try_abort_impl(3));
        assert_eq!(j.0, 1);
    }

    #[test]
    fn data_id_reads_charge_item() {
        let mut job = InstantPaymentBuyCollectionItemsSubJob::default();
        job.buy_param.buy_item[2].charge_item = 0xFFFF_FFFF;
        assert_eq!(job.data_id(2), -1);
        assert_eq!(job.data_id(-1), 0);
        assert_eq!(job.data_id(10), 0);
    }

    #[test]
    fn buy_set_extra_param_branches() {
        let mut job = InstantPaymentBuyCollectionItemsSubJob {
            tran: Some(5),
            ..Default::default()
        };
        job.set_extra_param(None);
        assert_eq!(job.buy_param, InstantPaymentTryBuyCollectionItemsParam::default());
        let mut p = InstantPaymentTryBuyCollectionItemsParam {
            buy_item_count: 1,
            ..Default::default()
        };
        p.buy_item[0].charge_item = 9;
        job.set_extra_param(Some(&p));
        assert_eq!(job.buy_param, p);
    }

    #[test]
    fn transform_set_extra_param_branches() {
        let mut job: InstantPaymentTransformItemSubJob<u8> = InstantPaymentTransformItemSubJob::default();
        job.set_extra_param(None);
        assert_eq!(job.goods0.service_type, 0);
        let p = InstantPaymentTransformInfoParam {
            main_ingredient_retry_cost_item_id: 77,
            rest: 4,
        };
        job.set_extra_param(Some(&p));
        assert_eq!((job.transform_param, job.goods0.service_type), (p, 77));
    }
}
