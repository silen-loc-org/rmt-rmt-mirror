fun h(c: Boolean) = runCatching { if (c) 1 else error("no") }

fun h2(c: Boolean): Result<Int> {
    return runCatching { if (c) 1 else error("no") }
}

fun h3(c: Boolean): Result<Int> = runCatching {
    if (c) 1 else error("no")
}

fun h4(c: Boolean): Result<Int> = runCatching {
    if (c) 1
    else 2
}

fun h5(c: Boolean) = run { if (c) 1 else 2 }

fun h6(c: Boolean): Int = run {
    if (c) 1 else 2
}

fun k3(c: Boolean) = runCatching { if (c) 1 else throw IllegalStateException() }

fun k4(c: Boolean) = runCatching { val x = c; if (x) 1 else error("no") }

fun k5(c: Boolean) = run { if (c) 1 else error("no") }

fun k6(c: Boolean) = runCatching { if (c) error("no") else 1 }

fun k7(c: Boolean) = runCatching { c }

fun k9(c: Boolean) = runCatching { if (c) 1 else 2 + 1 }

fun main() {
    println(h(true).getOrNull())
    println(h2(false).isFailure)
    println(h3(true).getOrNull())
    println(h4(true).getOrNull())
    println(h5(true))
    println(h6(false))
    println(k3(true).getOrNull())
    println(k4(true).getOrNull())
    println(k5(true))
    println(k6(true).getOrNull())
    println(k7(true).getOrNull())
    println(k9(true).getOrNull())
}
