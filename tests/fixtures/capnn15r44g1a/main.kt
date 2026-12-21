fun longCap() {
    var n: Long? = 1L
    val g = { println(n!! + 3L) }
    g()
}

fun doubleCap() {
    var n: Double? = 1.5
    val g = { println(n!! + 3.0) }
    g()
}

fun boolCap() {
    var n: Boolean? = true
    val g = { println(n!!) }
    g()
}

fun charCap() {
    var n: Char? = 'a'
    val g = { println(n!!) }
    g()
}

fun valCap() {
    val n: Int? = 1
    val g = { println(n!! + 3) }
    g()
}

fun stmtCap() {
    var n: Int? = 1
    val g = { n!!; println(0) }
    g()
}

fun strCap() {
    var n: Int? = 1
    val g = { println(n!!.toString()) }
    g()
}

fun intCap() {
    var n: Int? = 1
    val g = { println(n!! + 3) }
    g()
}

fun nullCap(x: Int?) {
    var n: Int? = x
    val g = { println(n!! + 3) }
    g()
}

fun main() {
    longCap()
    doubleCap()
    boolCap()
    charCap()
    valCap()
    stmtCap()
    strCap()
    intCap()
    nullCap(4)
}
