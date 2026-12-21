fun c(): Boolean = System.nanoTime() > 0

fun e(): Int {
    runCatching { return 3 }
    return 4
}

fun f(): Int {
    run { return 3 }
    return 4
}

fun g(): Int {
    1.let { return 3 }
    return 4
}

fun h(): Int {
    run { throw IllegalStateException() }
    return 4
}

fun k(): Int {
    runCatching { return 3 }
    println("x")
    return 4
}

fun a4(): Int {
    runCatching { if (c()) return 3; 5 }
    return 4
}

fun a6() {
    runCatching { return }
    println(2)
}

fun a7(): Int {
    runCatching { return 3 }
    println(1)
    println(2)
    return 4
}

fun a9(): Int {
    runCatching { throw IllegalStateException() }
    println(1)
    return 4
}

fun main() {
    println(e())
    println(f())
    println(g())
    println(k())
    println(a4())
    a6()
    println(a7())
    println(a9())
}
