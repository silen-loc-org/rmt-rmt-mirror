fun inc(b: Boolean): Int {
    var x = 0
    if (b) run { x++ }
    return x
}

fun dec(b: Boolean): Int {
    var x = 5
    if (!b) run { x-- }
    return x
}

fun both(b: Boolean): Int {
    var x = 0
    if (b) run { x++ }
    if (!b) run { x-- }
    return x
}

fun inLoop(n: Int): Int {
    var x = 0
    var i = 0
    while (i < n) {
        if (i % 2 == 0) run { x++ }
        i++
    }
    return x
}

fun main() {
    println(inc(true))
    println(inc(false))
    println(dec(true))
    println(dec(false))
    println(both(true))
    println(both(false))
    println(inLoop(5))
}
