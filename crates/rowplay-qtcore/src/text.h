// SPDX-License-Identifier: GPL-3.0-or-later
// Text between Rust and Qt.
#pragma once

#include <QtCore/QString>

#include "rust/cxx.h"

namespace rowplay {

inline QString to_qstring(rust::Str text)
{
    return QString::fromUtf8(text.data(), static_cast<qsizetype>(text.size()));
}

inline rust::String to_rust(const QString &text)
{
    const QByteArray utf8 = text.toUtf8();
    return rust::String(utf8.constData(), static_cast<std::size_t>(utf8.size()));
}

} // namespace rowplay
