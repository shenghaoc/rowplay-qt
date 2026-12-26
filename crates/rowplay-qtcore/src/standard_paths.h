// SPDX-License-Identifier: GPL-3.0-or-later
// QStandardPaths for src/standard_paths.rs.
#pragma once

#include <QtCore/QCoreApplication>
#include <QtCore/QDir>
#include <QtCore/QStandardPaths>

#include "rowplay-qtcore/src/text.h"

namespace rowplay {

inline void set_application(rust::Str name, rust::Str domain)
{
    QCoreApplication::setApplicationName(to_qstring(name));
    QCoreApplication::setOrganizationDomain(to_qstring(domain));
}

inline rust::String location(QStandardPaths::StandardLocation location)
{
    return to_rust(QDir::toNativeSeparators(QStandardPaths::writableLocation(location)));
}

inline rust::String home_location()
{
    return location(QStandardPaths::HomeLocation);
}

inline rust::String app_local_data_location()
{
    return location(QStandardPaths::AppLocalDataLocation);
}

inline rust::String state_location()
{
    return location(QStandardPaths::StateLocation);
}

} // namespace rowplay
