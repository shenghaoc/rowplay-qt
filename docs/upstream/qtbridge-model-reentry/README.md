# Upstream report: an exclusive model-proxy receiver and synchronous Qt re-entry

Target: `qt/qtbridge-rust`, Qt Bridges (`QTBRIDGES`) issue tracker.
Classification: qtbridge model-proxy aliasing and soundness defect.
Status: qtbridge 0.3.0 has the defect. qtbridge 0.4.1 does not. This report
is not filed upstream.

## Summary

A mutable QListModel slot that calls `reset()` aborts in optimised builds
when a QML view synchronously asks for `roleNames()` during
`beginResetModel()`. qtbridge holds an exclusive Rust reference to its model
proxy across the foreign call. Qt re-enters the same proxy through the C++
back-pointer. This aliasing contract lets the optimiser remove the handoff
stores that the callback uses. Debug passes and release fails. A change in
qtbridge only, to shared receivers on the outbound Rust proxy, corrects the
optimised reset.

The reproducer uses no RowPlay source.

## Versions and platforms

| Component | Version |
|---|---|
| qtbridge / qtbridge-interfaces | 0.3.0 |
| CXX / cxx-build | 1.0.198 |
| CXX-Qt / cxx-qt-lib | 0.10.0 |
| cxx-gen | 0.7.198 |
| Rust | 1.98.1 (LLVM 22.1.8) |
| Qt | 6.11.2 |

The failure occurs on Linux x86_64 and macOS arm64. The controlled matrix
below is from macOS 27.0 (26A428), arm64, Apple clang 21.0.0, with the native
Cocoa platform.

## Reproducer and results

The [source and locked dependency graph](reproducer/) give three exposure
paths. Select one with a Cargo feature.

| Variant | Debug | Optimised release |
|---|---|---|
| `singleton` | PASS 3/3 | FAIL 3/3 |
| `creatable` | PASS 3/3 | FAIL 3/3 |
| `initial` (`set_initial_object` + required root property) | PASS 3/3 | FAIL 3/3 |

Each failure contains `Failed to borrow for role_names: BorrowError` and
aborts (SIGABRT) at the CXX FFI boundary. A pass has three conditions:

- The reset returns.
- The count of the view changes from 0 to 1.
- The process prints `reset survived` and exits 0.

Each variant does this check itself. Its QML exits 0 only after the 0 → 1
change. If not, it prints the two counts and exits 2. `src/main.rs` returns
the status of the event loop as the process status. A copy whose reset
leaves the model empty exits 2 in all three variants.

Singleton registration is not necessary. The `initial_selfref` variant is an
invalid control: it has no required root property, reports an
initial-property error and does not do the reset.

| Controlled singleton build | Result |
|---|---|
| Ordinary release | FAIL 3/3 |
| Only qtbridge-interfaces at O0 | PASS 3/3 |
| Patched qtbridge, debug | PASS 3/3 |
| Patched qtbridge, release | PASS 5/5 |
| Patched qtbridge, release, `codegen-units=1` | PASS 3/3 |
| qtbridge 0.4.1 from crates.io, release, `codegen-units=1` (Linux x86_64, Qt 6.11.3) | PASS 3/3 |

The patched build also passes 3/3 for each variant in each profile. Only the
qtbridge source changed: Qt, Rust, CXX, CXX-Qt, cxx-qt-lib, cxx-gen, the
reproducer and the QML stayed the same. O0 contains the defect but does not
correct the source.

To use this bundle, copy this directory out of RowPlay. Put an upstream
checkout adjacent to `reproducer/`:

```sh
git clone https://github.com/qt/qtbridge-rust.git qtbridge
git -C qtbridge checkout d9a89bc
cd reproducer
export QMAKE="$HOME/Qt/6.11.2/macos/bin/qmake"
export DYLD_FRAMEWORK_PATH="$HOME/Qt/6.11.2/macos/lib"
export QT_QPA_PLATFORM=offscreen
cargo +1.98.1 run --locked --features singleton
cargo +1.98.1 run --locked --release --features singleton
cargo +1.98.1 run --locked --release --features singleton \
  --config profile.release.package.qtbridge-interfaces.opt-level=0
cargo +1.98.1 run --locked --release --features singleton \
  --config profile.release.codegen-units=1
```

- For the other variants, use `creatable` or `initial`.
- On Linux, select the qmake of the installed Qt and omit
  `DYLD_FRAMEWORK_PATH`.
- The macOS binary has no `LC_RPATH`, thus the framework path is necessary.
- The lockfile aligns the patch number of cxx-gen with CXX. Do not generate
  it again.
- The committed reproducer depends on qtbridge 0.3.0 by path.

To test the correction, apply the patch from the bundle root. Then run the
same commands without the O0 override:

```sh
git -C qtbridge apply ../qtbridge-0.3.0-shared-receiver.patch
```

## Callback chain and soundness defect

```text
mutable Rust model operation (slot holds RefMut)
→ qtbridge outbound base model notification (&mut Rust proxy)
→ Qt beginResetModel
→ synchronous modelAboutToBeReset
→ QML delegate model asks roleNames
→ C++ proxy re-enters the same Rust proxy through m_rustProxy
```

`try_store_handle_and_call_cpp_mut` stores `BorrowState::Mutable` (a tag and
the model fat pointer), calls C++, then restores the old state. When the
compiler inlines that helper into the exclusive proxy receiver, the receiver
is `noalias`. The foreign call gets a pointer that it loads from the proxy.
Its access through the back-pointer contradicts the live exclusive Rust
reference. Under that contract, the optimiser can remove the handoff writes.

The callback then finds no handoff and uses `RefCell::try_borrow`. This
conflicts with the mutable borrow of the slot, and the callback panics. CXX
aborts when the panic gets to the FFI boundary, which is correct behaviour.
LLVM optimises to the contract that qtbridge supplies. This is not an LLVM
defect.

The bridge is handwritten `qtbridge-interfaces` code with a direct
`#[cxx::bridge]`. CXX transports the declared contract. CXX-Qt does not
generate this proxy contract. The evidence shows no CXX defect.

## Source correction and codegen

The [patch](qtbridge-0.3.0-shared-receiver.patch) changes only
`crates/qtbridge-interfaces/src/qlist_model/proxy_rust.rs`. The outbound
wrappers take `&self`, and the callers use `&*proxy`. The model argument
stays `&mut dyn QListModelAdapter`. The C++ model operation continues to use
the pinned mutable C++ proxy. The patch changes 25 lines. The reset shows the
change:

```diff
- unsafe { &mut *proxy }.base_begin_reset_model(&mut *self);
+ unsafe { &*proxy }.base_begin_reset_model(&mut *self);
- pub fn base_begin_reset_model(&mut self, mut_ref: &mut dyn QListModelAdapter) {
+ pub fn base_begin_reset_model(&self, mut_ref: &mut dyn QListModelAdapter) {
      call_cpp_impl!(mut self, mut_ref, base_begin_reset_model())
  }
```

QListModel, QAbstractItemModel and QTableModel have the same receiver
pattern. The runtime tests here are for the QListModel reset only.
qtbridge 0.4.1 uses shared receivers in all its model proxies: `&mut *proxy`
occurs 57 times in `qtbridge-interfaces` 0.3.0 and 0 times in 0.4.1.

The [optimised IR and the assembly of the final binary](codegen/) show:

| Observation | Unpatched | Shared receiver patch |
|---|---|---|
| Rust proxy receiver | `noalias` | no exclusive `noalias` |
| Before C++ reset call | no Mutable tag/fat-pointer handoff stores | tag `2`, model pointer and vtable stored |
| Re-entry | fallback borrow and abort | intended handoff consumed |

The shared `base_role_names` path keeps its handoff and is a control in the
same crate. The IR is from a build with one codegen unit. The ordinary
release binaries use 16. The disassembly of the final binary agrees for
0.3.0.

## Controls and other versions

A CXX-Qt 0.10.0 QAbstractListModel that follows the documented custom-base
pattern passes debug 3/3 and release 3/3, for the creatable and the
`qml_singleton` variants. Its reset synchronously re-enters `roleNames` and
reads Rust state. Its generated code does not make the exclusive-reference
contract of the qtbridge proxy. The evidence does not implicate CXX-Qt.

qtbridge 0.2 has the same defect. An ordinary release with 16 codegen units
passes 3/3, because the handoff helper stays out of line. A release with
`codegen-units=1` fails 3/3, because the helper inlines into the exclusive
proxy frame. Thus `codegen-units=1` is a good regression probe together with
the ordinary release build.

A queued reset (`Qt.callLater`) in RowPlay fails at the same fallback
borrow.

## Related upstream records

A search of Qt Jira and Gerrit for qtbridge with reset, aliasing,
`role_names` and `BorrowError` found no equal report. Related records:

- [QTBRIDGES-332](https://bugreports.qt.io/browse/QTBRIDGES-332): panics from
  dropped or already-borrowed objects. It is not this defect.
- [QTBRIDGES-183](https://bugreports.qt.io/browse/QTBRIDGES-183): a Miri
  finding in the borrow handles for object access.
- [Gerrit 758088](https://codereview.qt-project.org/c/qt/qtbridge-rust/+/758088):
  a merged correction of the mutable-dispatch receiver. The model wrappers
  are a different path. Gerrit 758089 is its abandoned duplicate.

The GitHub mirror has issues and pull requests disabled.

## Artifact provenance

- `reproducer/` contains the Rust, the QML and the lockfile of the matrix,
  for qtbridge 0.3.0 at commit `d9a89bc`. The manifest path and the
  standalone `[workspace]` boundary are for portability.
- The patch is the tested diff against upstream. It is not a production
  dependency.
- The files in `codegen/` are excerpts from the macOS session.
- The patch keeps the licence terms of the Qt source. The reproducer
  sources are GPL-3.0-or-later.
