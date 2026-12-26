// SPDX-License-Identifier: GPL-3.0-or-later
// QSettings for src/settings.rs.
#pragma once

#include <memory>

#include <QtCore/QSettings>
#include <QtCore/QVariant>

#include "rowplay-qtcore/src/text.h"

namespace rowplay {

using QSettings = ::QSettings;

inline std::unique_ptr<QSettings> settings_native()
{
    return std::make_unique<QSettings>();
}

inline std::unique_ptr<QSettings> settings_ini(rust::Str path)
{
    return std::make_unique<QSettings>(to_qstring(path), QSettings::IniFormat);
}

inline bool settings_contains(const QSettings &settings, rust::Str key)
{
    return settings.contains(to_qstring(key));
}

inline bool settings_bool(const QSettings &settings, rust::Str key)
{
    return settings.value(to_qstring(key)).toBool();
}

// `ok` is false for an absent key and for a text that is not an integer.
inline std::int64_t settings_integer(const QSettings &settings, rust::Str key, bool &ok)
{
    return settings.value(to_qstring(key)).toLongLong(&ok);
}

inline rust::String settings_text(const QSettings &settings, rust::Str key)
{
    return to_rust(settings.value(to_qstring(key)).toString());
}

inline void settings_set_bool(QSettings &settings, rust::Str key, bool value)
{
    settings.setValue(to_qstring(key), value);
}

inline void settings_set_integer(QSettings &settings, rust::Str key, std::int64_t value)
{
    settings.setValue(to_qstring(key), QVariant::fromValue<qlonglong>(value));
}

inline void settings_set_text(QSettings &settings, rust::Str key, rust::Str value)
{
    settings.setValue(to_qstring(key), to_qstring(value));
}

inline void settings_remove(QSettings &settings, rust::Str key)
{
    settings.remove(to_qstring(key));
}

// Writes the changes and returns the QSettings::Status.
inline std::int32_t settings_sync(QSettings &settings)
{
    settings.sync();
    return static_cast<std::int32_t>(settings.status());
}

inline std::int32_t settings_status(const QSettings &settings)
{
    return static_cast<std::int32_t>(settings.status());
}

} // namespace rowplay
