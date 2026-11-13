fun both(a: Boolean, b: Boolean): Int {
    if (a && b) return 1
    return 2
}

fun either(a: Boolean, b: Boolean): Int {
    if (a || b) return 1
    return 2
}

fun negate(a: Boolean): Int {
    if (!a) return 1
    return 2
}

fun pick(a: Boolean, n: Int): Int {
    if (a && n > 2) return 1
    return 2
}

fun mixed(a: Boolean, b: Boolean, c: Boolean): Int {
    if (a && b || !c) return 1
    return 2
}

fun count(a: Boolean, n: Int): Int {
    var i = 0
    while (a && i < n) {
        i = i + 1
    }
    return i
}

fun main() {
    println(both(true, false))
    println(either(false, true))
    println(negate(false))
    println(pick(true, 3))
    println(mixed(false, true, true))
    println(count(true, 4))
}
