// SPDX-License-Identifier: GPL-3.0-or-later
// Writes the type description (`.qmltypes`) of the QML singletons that this
// process registered, from the QMetaObject of each one. CXX has no
// QMetaObject reader, and only the private QQmlMetaType lists the registered
// types.
#pragma once

#include <QtCore/qjsonvalue.h>
#include <QtCore/qmetaobject.h>
#include <QtCore/qtextstream.h>
#include <QtQml/private/qqmlmetatype_p.h>
#include <QtQml/private/qqmltype_p.h>

#include <algorithm>
#include <string>

#include "rust/cxx.h"

namespace rowplay {

// The `name` of a component: qtbridge gives the path of the Rust type
// (`crate::module::Type`).
inline QByteArray component_name(const QMetaObject &meta)
{
    const QByteArray path = meta.className();
    return path.mid(path.lastIndexOf(':') + 1);
}

// The name of a type for qmllint.
inline QByteArray type_name(QMetaType type)
{
    // The engine gives QML a JavaScript value for a QJsonValue. qmllint knows
    // the C++ type, which has no QML members, and refuses each read.
    if (type == QMetaType::fromType<QJsonValue>())
        return "QVariant";
    // The `i64` of Rust is `long` on Linux and `qlonglong` on macOS and
    // Windows. The file is the same on each system.
    if (type == QMetaType::fromType<long>() && sizeof(long) == sizeof(qlonglong))
        type = QMetaType::fromType<qlonglong>();
    else if (type == QMetaType::fromType<ulong>() && sizeof(ulong) == sizeof(qulonglong))
        type = QMetaType::fromType<qulonglong>();
    return type.name();
}

inline void write_method(QTextStream &out, const QMetaMethod &method)
{
    const bool returns = method.returnMetaType() != QMetaType::fromType<void>();
    const char *kind = method.methodType() == QMetaMethod::Signal ? "Signal" : "Method";
    out << "        " << kind;
    if (!returns && method.parameterCount() == 0) {
        out << " { name: \"" << method.name() << "\" }\n";
        return;
    }
    out << " {\n            name: \"" << method.name() << "\"\n";
    if (returns)
        out << "            type: \"" << type_name(method.returnMetaType()) << "\"\n";
    // The metaobject of qtbridge has no parameter names.
    for (int i = 0; i < method.parameterCount(); ++i)
        out << "            Parameter { type: \"" << type_name(method.parameterMetaType(i))
            << "\" }\n";
    out << "        }\n";
}

inline void write_component(QTextStream &out, const QQmlType &type)
{
    const QMetaObject &meta = *type.metaObject();
    out << "    Component {\n        name: \"" << component_name(meta) << "\"\n"
        << "        accessSemantics: \"reference\"\n"
        << "        prototype: \"" << meta.superClass()->className() << "\"\n"
        << "        exports: [\"" << type.qmlTypeName() << ' ' << type.version().majorVersion()
        << '.' << type.version().minorVersion() << "\"]\n"
        << "        isCreatable: false\n        isSingleton: true\n"
        << "        exportMetaObjectRevisions: [" << type.version().toEncodedVersion<quint16>()
        << "]\n";
    for (int i = meta.propertyOffset(); i < meta.propertyCount(); ++i) {
        const QMetaProperty property = meta.property(i);
        out << "        Property { name: \"" << property.name() << "\"; type: \""
            << type_name(property.metaType()) << "\"; read: \"" << property.name() << "\"; ";
        if (property.hasNotifySignal())
            out << "notify: \"" << property.notifySignal().name() << "\"; ";
        if (property.isConstant())
            out << "isConstant: true; ";
        // qtbridge gives each `Notify` property a WRITE accessor. The QML of
        // the application must not use it, thus the file says read-only.
        out << "index: " << i - meta.propertyOffset() << "; isReadonly: true; isFinal: true }\n";
    }
    for (int i = meta.methodOffset(); i < meta.methodCount(); ++i)
        write_method(out, meta.method(i));
    out << "    }\n";
}

inline rust::String qmltypes(rust::Str uri)
{
    const QString module = QString::fromUtf8(uri.data(), qsizetype(uri.size()));
    QList<QQmlType> types = QQmlMetaType::qmlSingletonTypes();
    types.removeIf([&](const QQmlType &type) {
        return type.module() != module || !type.isQObjectSingleton();
    });
    std::sort(types.begin(), types.end(), [](const QQmlType &a, const QQmlType &b) {
        return component_name(*a.metaObject()) < component_name(*b.metaObject());
    });
    QString text;
    QTextStream out(&text);
    out << "Module {\n";
    for (const QQmlType &type : std::as_const(types))
        write_component(out, type);
    out << "}\n";
    out.flush();
    return rust::String(text.toStdString());
}

} // namespace rowplay
