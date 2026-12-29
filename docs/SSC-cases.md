# SSC integration cases

The licensed `packages` test runs the cases below. Each case ID links to its Stata driver and can be passed to `STUFF_STATA_CASE`. The [testing guide](testing.md#ssc-packages) covers preparation and execution.

The runner compares each case's original results with those from formatting the caller. Where supported, it also compares package formatting, safe fixes, and both together. The [case files](../tests/fixtures/stata/cases/) specify the outputs and numerical tolerances.

The offline [SSC source tests](../crates/stuff/tests/ssc.rs) verify the package inventory and hashes. The manifest marks partial distributions as `source-only`. A case can still run when the pinned sources include all commands and helpers it needs.

The runner uses [prepare_ssc.py](../scripts/prepare_ssc.py) to fetch missing SSC datasets into `target/ssc/` on demand. It checks each file against the [manifest](../tests/fixtures/ssc/manifest.toml). The datasets stay out of Git.

## Shared inputs

- [cross_section](../tests/fixtures/stata/data/cross_section.do) is a nine-row fixture with two labeled groups, ties, outliers, and one extended missing value.
- [regression](../tests/fixtures/stata/data/regression.do) is a seven-row fixture. Six rows yield a slope of 2 and an intercept of 3. The last has a missing outcome.
- [panel](../tests/fixtures/stata/data/panel.do) simulates 960 observations for 120 units over eight periods. Three cohorts adopt treatment in periods 3, 5, and 7. A fourth cohort stays untreated. Fixed seeds generate covariates, an endogenous regressor, an instrument, and event counts.
- [two_period](../tests/fixtures/stata/data/two_period.do) generates 240 rows with two outcomes. The panel follows 120 people for two periods. The repeated cross-sections cover 240 distinct people. Both have a treatment effect of 2.
- `csdid/mpdta.dta` is the Callaway and Sant'Anna county panel distributed with SSC's `csdid`. It covers teen employment and population in 500 US counties from 2003 to 2007. The [SSC manifest](../tests/fixtures/ssc/manifest.toml) records its source and SHA-256 hash.
- `sysuse:auto` loads Stata's 1978 automobile dataset with 74 cars.
- `sysuse:nlsw88` loads Stata’s 1988 National Longitudinal Survey of Women extract with 2,246 observations.

## Packages

### apc

- [apc](../tests/fixtures/stata/cases/apc.do) uses female death counts (`death_f`) and exposure (`exp_f`) from `apc/apc_example_data.dta`. The sample covers 152 age and period combinations through age 90. It compares Poisson models fitted with `apc_ie` and `apc_cglim` using Newton–Raphson and iteratively reweighted least squares. It checks the age, period and cohort constraints, fitted means and deviance.

### asdoc

- [asdoc](../tests/fixtures/stata/cases/asdoc.do) fits `y` on `x` using six of the seven rows in the `regression` fixture and exports a Word-compatible table. It checks the estimation sample size, slope, and table entries for the coefficient, standard error, and constant.
- [asdoc_auto](../tests/fixtures/stata/cases/asdoc_auto.do) summarizes price, `mpg`, repair rating, headroom and trunk for the 63 cars priced above 4,000 in `sysuse:auto`, then appends all 74 cars. It checks both table titles and their order, labels, nonmissing counts and two-decimal statistics.
- A parser refusal blocks package variants. The caller comparison still runs.

### avar

- [avar](../tests/fixtures/stata/cases/avar.do) reproduces the certification script’s 100 observations with seed 12345 and groups of five. It reconstructs classical and robust OLS covariance matrices, compares robust and clustered moments with `matrix opaccum` and checks the matrix returned through `smata()`.

### byperron

- [byperron](../tests/fixtures/stata/cases/byperron.do) uses a [seeded quarterly series](../tests/fixtures/stata/data/structural_break.do) with 96 observations and a slope change in 2011q1. It compares the full-spectrum break date with an independent least-squares search. It checks all three methods’ statistics and critical values, plus rejection of reversed band limits.

### coefplot

- [coefplot](../tests/fixtures/stata/cases/coefplot.do) fits `y` on `x` using the six complete rows in the seven-row `regression` fixture. It generates plotting variables without drawing a graph. It checks the slope, standard error, and 95% confidence limits against the fitted model.
- [coefplot_auto](../tests/fixtures/stata/cases/coefplot_auto.do) fits separate domestic and foreign price regressions in `sysuse:auto` using `mpg`, headroom, trunk, length and turn. It checks model and coefficient order, estimates, standard errors and 95% limits for all slopes and for `keep(mpg turn)`.

### csdid

- [csdid](../tests/fixtures/stata/cases/csdid.do) estimates group-time effects on `y` in the simulated `panel` (120 units over eight periods). It checks overall, cohort, and event-time summaries. It verifies the estimates and intervals in the dataset saved by `csdid_plot`.
- [csdid_mpdta](../tests/fixtures/stata/cases/csdid_mpdta.do) checks the panel keys and cohort sizes in `csdid/mpdta.dta` (2,500 county-years). It compares the 2004 cohort’s first treatment effect on log teen employment (`lemp`) with the change in county means from 2003 to 2004, using not-yet-treated and never-treated controls separately.
- [csdid_cov](../tests/fixtures/stata/cases/csdid_cov.do) adds log population (`lpop`) to the county model. It compares cohort and event-time summaries with those reconstructed from saved influence functions and checks the exported event plot data. Both county cases compare estimation samples, coefficients and covariance matrices.

### csdid-1

- [csdid_legacy](../tests/fixtures/stata/cases/csdid_legacy.do) uses the simulated `panel` (120 units over eight periods) to estimate group-time effects and weights with `csdid` 1.x. It checks overall and event-time estimates and recovers the overall effect from saved influence functions with `csdid_stats`.
- [csdid_legacy_cov](../tests/fixtures/stata/cases/csdid_legacy_cov.do) uses the 2,500 county-years in `csdid/mpdta.dta` to estimate effects on log employment with log population as a control. It compares simple and event-time estimates with summaries from saved influence functions for both control groups. It repeats a seeded wild bootstrap to check reproducibility.
- The package variants exclude the refused `csdid_plot.ado` helper.

### csdid2

- [csdid2](../tests/fixtures/stata/cases/csdid2.do) uses the simulated `panel` (120 units over eight periods) to estimate group-time, overall, and event-time effects. It verifies that `csdid2_plot` creates a graph and returns the same table as `estat event`.
- [csdid2_mpdta](../tests/fixtures/stata/cases/csdid2_mpdta.do) uses log employment in `csdid/mpdta.dta` with never-treated and not-yet-treated controls. It checks the 2004 contrast against county mean changes, compares direct cohort and calendar aggregates with `estat` and checks overlapping event windows and the plot table.

### drdid

- [drdid](../tests/fixtures/stata/cases/drdid.do) uses the 240-row `two_period` simulation. Panel regression uses `y` for 120 people observed twice. Doubly robust inverse probability weighting uses `outcome` for 240 distinct people in repeated cross-sections. Both designs must recover the effect of 2 with positive variance.
- [drdid_cov](../tests/fixtures/stata/cases/drdid_cov.do) adds a binary baseline covariate and seeded, centered shocks to the 240 rows of `two_period`. The covariate predicts treatment and untreated growth. Panel and repeated cross-section fits with `drimp`, `dripw` and `reg` must recover the effect of 2 and agree with `all`. The case repeats a seeded panel bootstrap.

### estout

- [estout](../tests/fixtures/stata/cases/estout.do) checks that six of the seven rows in the `regression` fixture enter the fit of `y` on `x`. It exports the model with `estout` (TSV) and `esttab` (CSV). Both tables must contain the expected slope and intercept.
- [estout_auto](../tests/fixtures/stata/cases/estout_auto.do) stores two regressions on the 74 cars in `sysuse:auto`, price on weight and turn on weight and origin. It checks row and model order, four-decimal coefficients and standard errors, blank cells and counts in the returned matrices and exported TSV and CSV tables. It verifies that `eststo clear` removes both models.
- The runner also checks that it detects a changed table cell, a command resolved outside the staged package, and an early driver exit.

### eventstudyinteract

- [eventstudyinteract](../tests/fixtures/stata/cases/eventstudyinteract.do) estimates interaction-weighted effects on `y` in the simulated `panel` with unit and period fixed effects. It checks cohort shares using all 960 rows with never-treated controls and 540 rows with last-treated controls.
- [eventstudyinteract_mpdta](../tests/fixtures/stata/cases/eventstudyinteract_mpdta.do) uses log employment from `csdid/mpdta.dta` with county and year effects and county clustering. It reconstructs five event estimates from cohort effects and shares. The never-treated comparison uses 2,500 county-years with and without `lpop`. The last-treated comparison uses 764 county-years before 2007.

### eventstudyweights

- [eventstudyweights](../tests/fixtures/stata/cases/eventstudyweights.do) uses the simulated `panel` (120 units over eight periods) to recover weights for the 24 treated cohort-period cells. It checks that the weights sum to one within each lead, onset, and lag category.
- [eventstudyweights_mpdta](../tests/fixtures/stata/cases/eventstudyweights_mpdta.do) derives four event bins from `csdid/mpdta.dta`, omitting the year before treatment. It checks all 15 treated cohort and time combinations against independent fixed-effects regressions, verifies sums across bins and reads back the spreadsheet headers and weights.

### freduse

- [freduse_local](../tests/fixtures/stata/cases/freduse_local.do) writes two invented series as local text files in the HTML format read by `_freduse2`. It checks dates, names, values, missing observations, the union of dates after merging on `daten` and rejection of malformed input. The case uses the staged Mata library and makes no live FRED requests.

### ftools

- [fcollapse](../tests/fixtures/stata/cases/fcollapse.do) aggregates `value` by `group` in the nine-row `cross_section` fixture. It checks that North and South each have four nonmissing values and that their sums are −92 and 121, respectively. A parser refusal blocks package variants for this case.
- [fcollapse_nlsw88](../tests/fixtures/stata/cases/fcollapse_nlsw88.do) compares sums, nonmissing counts and means of hours worked in `sysuse:nlsw88` with `collapse` across 13 industry groups, including the missing group. The refusal of `fcollapse.ado` limits this case to the caller comparison.
- [fsort](../tests/fixtures/stata/cases/fsort.do) sorts the nine rows of the `cross_section` fixture by `value` and `id`. It checks tie order and the position of the extended missing value. Package variants exclude `fcollapse.ado`.
- [flevelsof_auto](../tests/fixtures/stata/cases/flevelsof_auto.do) compares repair-rating levels in `sysuse:auto` with `levelsof`, with and without missing values. It checks all 74 rows against `sort rep78 make`. `fsort` requires keys of one type, so the case encodes make in alphabetical order.

### hdfe

- [hdfe](../tests/fixtures/stata/cases/hdfe.do) removes turn and trunk effects from price, weight and length in `sysuse:auto`. It checks that the original columns survive, the residuals sum to nearly zero within each group and the slopes on 65 retained cars agree with `reghdfe` and explicit indicators.

### ipfraking

- [ipfraking](../tests/fixtures/stata/cases/ipfraking.do) uses the [trips generator](../tests/fixtures/stata/data/trips.do) adapted from Kolenikov’s example. It simulates 96,783 passengers and 3,654 survey responses across 21 stations and five dayparts. It uses the same collapsed cells for the sample and population. Both raking and linear weighting must recover the population totals for 42 boarding cells and 24 alighting cells.

### ivreg2

- [ivreg2](../tests/fixtures/stata/cases/ivreg2.do) uses all 960 rows of the simulated `panel` to regress `y` on `endog` and `x`, with `z` as the instrument for `endog`. It checks the first stage, instrument strength, and an estimated coefficient between 1.8 and 2.2.
- [ivreg2_auto](../tests/fixtures/stata/cases/ivreg2_auto.do) instruments `mpg` with `turn` and `trunk` in a price regression on all 74 cars in `sysuse:auto`. It checks the `foreign` and `mpg` coefficients before and after partialling out `gear_ratio` with no weights and with four types of weights. It checks the unweighted first stage and records the Sargan statistic.

### ivreg210

- [ivreg210](../tests/fixtures/stata/cases/ivreg210.do) uses all 960 rows of the simulated `panel` to fit `y` on `endog` and `x` with `z` as the instrument for `endog`. It checks the full sample, first stage, instrument strength, and coefficient range.
- [ivreg210_auto](../tests/fixtures/stata/cases/ivreg210_auto.do) marks the first car in `sysuse:auto` as a singleton and instruments `mpg` with weight and turn. It tracks changes in the coefficient and standard error after partialling out the singleton. The full model has a missing Hansen J. The partialled model’s J must match the robust score test.

### ivreghdfe

- [ivreghdfe](../tests/fixtures/stata/cases/ivreghdfe.do) uses all 960 rows of the simulated `panel` to fit `y` on `endog` and `x` with instrument `z` and unit and period fixed effects. It checks the first stage, instrument strength, and the coefficient on `endog`.
- [ivreghdfe_auto](../tests/fixtures/stata/cases/ivreghdfe_auto.do) uses the 69 cars in `sysuse:auto` with repair ratings. It instruments length with `gear_ratio` in a price regression that controls for weight and absorbs repair ratings. It checks three solver settings against explicit indicators and a direct first-stage regression.

### moremata

- [moremata](../tests/fixtures/stata/cases/moremata.do) calls `mm_median()` on `price` for 74 cars in Stata's `sysuse:auto` and on `x` for all 960 rows of the simulated `panel`. Both medians must agree with Stata's 50th percentile.
- [moremata_greedy_auto](../tests/fixtures/stata/cases/moremata_greedy_auto.do) estimates propensity scores from weight, `mpg` and turn in `sysuse:auto`. It matches foreign cars to domestic cars without replacement, first without a distance limit and then with a caliper of 0.2. It checks match indices, distances, unmatched counts and mean price differences against an independent greedy pass.
- Both cases resolve their compiled function from the staged `lmoremata.mlib`. The runner formats the caller and leaves the Moremata sources and library unchanged.

### oaxaca

- [oaxaca](../tests/fixtures/stata/cases/oaxaca.do) uses `oaxaca/oaxaca.dta`, an excerpt from the 1998 Swiss Labor Market Survey distributed with SSC’s `oaxaca`. The wage regression uses 751 men and 683 women with complete data on log wages, education, experience and tenure. It checks group means and verifies that the threefold and pooled twofold decompositions both recover the log wage gap.

### outreg2

- [outreg2](../tests/fixtures/stata/cases/outreg2.do) exports a plain text table for the regression of `y` on `x` using the six complete rows in the seven-row `regression` fixture. It checks the slope, standard error, intercept, and observation count.
- [outreg2_auto](../tests/fixtures/stata/cases/outreg2_auto.do) fits two `mpg` regressions on all 74 cars in `sysuse:auto`. Both include origin, weight and headroom. The full model adds trunk, length, turn and displacement. It checks the appended columns, blank cells, coefficients, standard errors, sample sizes, R² and log likelihood.
- A parser refusal blocks package variants. The caller comparison still runs.

### ppmlhdfe

- [ppmlhdfe](../tests/fixtures/stata/cases/ppmlhdfe.do) fits a Poisson model to `events` in all 960 rows of the simulated `panel`, including zeros. The predictors are `x` and `treated`. It absorbs unit and period fixed effects and checks convergence, sample membership, and positive fitted means.
- [ppmlhdfe_exposure](../tests/fixtures/stata/cases/ppmlhdfe_exposure.do) adds varying service exposure and seeded accident counts to the 960 rows of `panel`, then adds eight observations for a group with no accidents. It compares exposure and log-offset fits with explicit group indicators in `poisson`, including predictions and clustered covariance. The default algorithm counts the eight exclusions during singleton removal. `separation(ir)` counts the same rows as separated.

### ranktest

- [ranktest_auto](../tests/fixtures/stata/cases/ranktest_auto.do) adapts the 2.0.03 certification loop to `ranktest` 2.0.04 and all 74 cars in `sysuse:auto`. It compares both canonical correlations for `(price mpg)` and `(weight length turn trunk)` with `canon`. Each fit runs with and without a constant, using no weights, frequency weights or analytic weights. The test weights are row numbers after sorting by make.

### reghdfe

- [reghdfe](../tests/fixtures/stata/cases/reghdfe.do) regresses `y` on `endog` and `x` in all 960 rows of the simulated `panel` with unit and period fixed effects. It checks convergence and verifies that fitted values plus residuals recover the outcome.
- [reghdfe_auto](../tests/fixtures/stata/cases/reghdfe_auto.do) regresses price on weight and length for the 69 cars in `sysuse:auto` with repair ratings. It compares absorbed repair effects with explicit indicators, including residuals, predictions and cluster-adjusted covariance. A second fit absorbs repair and origin and excludes one deliberately isolated car.

### require

- [require](../tests/fixtures/stata/cases/require.do) checks the staged `ftools` version. It expects success for a minimum of 2.50.0 and return code 2226 for 2.50.1. It uses no dataset.
- [require_file](../tests/fixtures/stata/cases/require_file.do) writes local requirements for `ftools` and `reghdfe` without loading data. It compares versions and failure codes with direct checks, exercises strict mode with the unversioned `ftab` helper and verifies that the private package tree stays unchanged.

### staggered

- [staggered](../tests/fixtures/stata/cases/staggered.do) uses the simulated `panel` (120 units over eight periods) to estimate event-study effects on `y` with the `cs` and `sa` methods. It compares estimates and covariance matrices and checks the full sample and event times 0 and 1. The same panel supports the help example’s longer window from 0 to 4 with the simple and event-study estimands together.
- [staggered_mpdta](../tests/fixtures/stata/cases/staggered_mpdta.do) uses log employment in `csdid/mpdta.dta`, coding never-treated counties as adopting in 2008. It compares joint and separate simple, cohort, calendar and event-study estimates for event times 0 through 3. It repeats 49 seeded Fisher permutations and checks the resulting p-values.

### winsor2

- [winsor2](../tests/fixtures/stata/cases/winsor2.do) winsorizes `value` at the 25th and 75th percentiles in the nine-row `cross_section` fixture. Eight values are nonmissing. It checks that nonmissing values fall between 2 and 8 after clipping and that missing values stay missing.
- [winsor2_nlsw88](../tests/fixtures/stata/cases/winsor2_nlsw88.do) checks wage and hours by `idcode` for all 2,246 women in `sysuse:nlsw88`. It compares labeled suffix and replacement results with independently computed industry percentiles, including missing industry codes. It also checks which wages exceed the full sample’s 99th percentile and become missing after trimming.
