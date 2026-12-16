// A primitive local or parameter as the argument of `with` (row 15u22c6b): values and statements.
fun showLocal() {
    val xi = 5
    with(xi) { println(this) }
}

fun localValue(): Int {
    val xi = 5
    val r = with(xi) { this + 1 }
    return r
}

fun paramShow(p: Int) {
    with(p) { println(this) }
}

fun paramTimes(p: Int): Int {
    val r = with(p) { this * 3 }
    return r
}

fun charParam(c: Char) {
    with(c) { println(this) }
}

fun charLocal(): Char {
    val cc = 'q'
    val r = with(cc) { this }
    return r
}

fun paramPlus(p: Int) {
    with(p) { println(this + 2) }
}

fun main() {
    showLocal()
    println(localValue())
    paramShow(7)
    println(paramTimes(4))
    charParam('z')
    println(charLocal())
    paramPlus(3)
}
