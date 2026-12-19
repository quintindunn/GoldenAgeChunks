#!/usr/bin/env bash

# Select an exact Java major version for a reference-game validator.
# Call select_java_runtime <required-major>; it exports JAVA_BIN and JAVAC_BIN.

select_java_runtime() {
    local required_major="$1"
    local java_home="${REFERENCE_JAVA_HOME:-}"
    local candidate

    if [[ -z "$java_home" ]]; then
        for candidate in \
            "/usr/lib/jvm/java-${required_major}-openjdk-amd64" \
            "/usr/lib/jvm/java-${required_major}-openjdk" \
            /usr/lib/jvm/jdk-${required_major}*; do
            if [[ -x "$candidate/bin/java" && -x "$candidate/bin/javac" ]]; then
                java_home="$candidate"
                break
            fi
        done
    fi

    if [[ -z "$java_home" || ! -x "$java_home/bin/java" || ! -x "$java_home/bin/javac" ]]; then
        echo "reference validation requires a Java $required_major JDK" >&2
        echo "set REFERENCE_JAVA_HOME to its installation directory" >&2
        return 2
    fi

    JAVA_BIN="$java_home/bin/java"
    JAVAC_BIN="$java_home/bin/javac"
    local java_version
    local javac_version
    java_version=$($JAVA_BIN -version 2>&1 | sed -nE 's/.*version "([^"]+)".*/\1/p' | head -1)
    javac_version=$($JAVAC_BIN -version 2>&1 | sed -nE 's/.* ([0-9]+)(\.[0-9]+)?.*/\1/p' | head -1)

    local actual_java_major
    if [[ "$java_version" == 1.* ]]; then
        actual_java_major=${java_version#1.}
        actual_java_major=${actual_java_major%%.*}
    else
        actual_java_major=${java_version%%.*}
    fi

    local compiler_matches=false
    if [[ "$javac_version" == "$required_major" || "$required_major" == 8 && "$javac_version" == 1 ]]; then
        compiler_matches=true
    fi

    if [[ "$actual_java_major" != "$required_major" || "$compiler_matches" != true ]]; then
        echo "required Java $required_major, found java=$java_version javac=$javac_version" >&2
        return 2
    fi

    echo "Using Java $java_version for reference validation"
}
