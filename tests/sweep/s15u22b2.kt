fun e(): Int {
    runCatching { return 3 }
    return 4
}

fun k(): Int {
    runCatching { return 3 }
    println("x")
    return 4
}

fun f(): Int {
    run { return 5 }
    return 6
}

fun g(): Int {
    1.let { return 7 }
    return 8
}

fun h(): Int {
    run { throw IllegalStateException("h") }
    return 9
}

fun main() {
    println(e())
    println(k())
    println(f())
    println(g())
    println(runCatching { h() }.isFailure)
}
