// SPDX-License-Identifier: GPL-3.0-or-later
// QLocale for src/locale.rs.
#pragma once

#include <memory>

#include <QtCore/QDate>
#include <QtCore/QLocale>
#include <QtCore/QTime>

#include "rust/cxx.h"

namespace rowplay {

using QLocale = ::QLocale;

inline QString to_qstring(rust::Str text)
{
    return QString::fromUtf8(text.data(), static_cast<qsizetype>(text.size()));
}

inline rust::String to_rust(const QString &text)
{
    const QByteArray utf8 = text.toUtf8();
    return rust::String(utf8.constData(), static_cast<std::size_t>(utf8.size()));
}

inline std::unique_ptr<QLocale> locale_new(rust::Str language)
{
    auto locale = std::make_unique<QLocale>(to_qstring(language));
    // The app writes 2000 m, not 2,000 m, as the monitor does.
    locale->setNumberOptions(QLocale::OmitGroupSeparator);
    return locale;
}

inline rust::String locale_number(const QLocale &locale, double value, std::int32_t decimals)
{
    return to_rust(locale.toString(value, 'f', decimals));
}

inline rust::String locale_long_date_format(const QLocale &locale)
{
    return to_rust(locale.dateFormat(QLocale::LongFormat));
}

inline rust::String locale_date(const QLocale &locale, std::int32_t year, std::int32_t month,
                                std::int32_t day, rust::Str format)
{
    return to_rust(locale.toString(QDate(year, month, day), to_qstring(format)));
}

inline rust::String locale_time(const QLocale &locale, std::int32_t hour, std::int32_t minute)
{
    return to_rust(locale.toString(QTime(hour, minute), QLocale::ShortFormat));
}

} // namespace rowplay
