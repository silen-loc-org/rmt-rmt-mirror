// Ref cells of the other primitive kinds (`LongRef`, `BooleanRef`, ...) and of a nullable primitive and a
// type parameter (`ObjectRef`), for locals captured by a non-inline lambda and written there.
fun longCell(): Long {
    var l = 1L
    val g = { l = l + 2L }
    g()
    return l
}

fun booleanCell(): Boolean {
    var b = true
    val g = { b = !b }
    g()
    return b
}

fun doubleCell(): Double {
    var d = 1.5
    val g = { d = d + 2.0 }
    g()
    return d
}

fun floatCell(): Float {
    var f = 1.5f
    val g = { f = f + 2.0f }
    g()
    return f
}

fun charCell(): Char {
    var c = 'a'
    val g = { c = c + 1 }
    g()
    return c
}

fun shortCell(): Short {
    var s: Short = 1
    val g = { s = 3 }
    g()
    return s
}

fun defaults() {
    var l = 0L
    var b = false
    var c = 'a'
    var d = 0.0
    var f = 0.0f
    var n: Int? = null
    val g = { l = 5L; b = true; c = 'b'; d = 2.5; f = 1.5f; n = 4 }
    g()
    println(l)
    println(b)
    println(c)
    println(d)
    println(f)
    println(n)
}

fun defaultsWritten() {
    var l = 0L
    var d = 0.0
    var b = false
    val g = { l = l + 1L; d = d + 1.0; b = !b }
    g()
    println(l)
    println(d)
    println(b)
}

fun nullableInt(): Int? {
    var n: Int? = 1
    val g = { n = 3 }
    g()
    return n
}

fun <T> generic(x: T): T {
    var v = x
    val g = { v = x }
    g()
    return v
}

fun main() {
    println(longCell())
    println(booleanCell())
    println(doubleCell())
    println(floatCell())
    println(charCell())
    println(shortCell())
    defaults()
    defaultsWritten()
    println(nullableInt())
    println(generic(3))
}
