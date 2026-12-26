// SPDX-License-Identifier: GPL-3.0-or-later
// qInstallMessageHandler for src/messages.rs.
#pragma once

#include <QtCore/QtLogging>

#include "rowplay-qtcore/src/text.h"

namespace rowplay {

// The Rust functions of the bridge.
void log_debug(rust::Str line) noexcept;
void log_info(rust::Str line) noexcept;
void log_warning(rust::Str line) noexcept;
void log_error(rust::Str line) noexcept;

inline QtMessageHandler previous_handler = nullptr;

inline void handle_message(QtMsgType type, const QMessageLogContext &context, const QString &message)
{
    // Not qFormatLogMessage: QT_MESSAGE_PATTERN can omit the category.
    const char *category = context.category ? context.category : "default";
    const rust::String line = to_rust(QString::fromUtf8(category) + QLatin1String(": ") + message);
    switch (type) {
    case QtDebugMsg:
        log_debug(line);
        break;
    case QtInfoMsg:
        log_info(line);
        break;
    case QtWarningMsg:
        log_warning(line);
        break;
    case QtCriticalMsg:
    case QtFatalMsg:
        log_error(line);
        break;
    }
    previous_handler(type, context, message);
}

inline void install_message_handler()
{
    previous_handler = qInstallMessageHandler(nullptr);
    qInstallMessageHandler(handle_message);
}

inline void restore_message_handler()
{
    qInstallMessageHandler(previous_handler);
}

} // namespace rowplay
