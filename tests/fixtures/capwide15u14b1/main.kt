fun fact(n: Int): Long {
    var r = 1L
    repeat(n) { r = r * 2 }
    return r
}

fun twice(n: Int): Long {
    var r = 0L
    repeat(n) { r = r + 2 }
    return r
}

fun pair(n: Int): Long {
    var r = 1L
    var q = 2L
    repeat(n) {
        r = r * 2
        q = q + r
    }
    return r + q
}

fun afterLoop(n: Int): Long {
    var r = 1L
    repeat(n) { r = r * 2 }
    val z = 3
    return r + z
}

fun half(n: Int): Double {
    var d = 0.0
    repeat(n) { d = d + 1.5 }
    return d
}

fun label(n: Int): String? {
    var s: String? = null
    repeat(n) { s = "x" }
    return s
}

fun count(n: Int): Int {
    var k = 0
    var t = 3
    repeat(n) {
        k = k + t
        t = t + 1
    }
    return k
}

fun main() {
    println(fact(3))
    println(twice(3))
    println(pair(3))
    println(afterLoop(3))
    println(half(3))
    println(label(2))
    println(count(3))
}
