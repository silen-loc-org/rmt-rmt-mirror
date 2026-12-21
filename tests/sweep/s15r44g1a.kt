// `!!` of a captured nullable primitive read in a lambda (row 15r44g1a): the captured cell's `Object` is checked, then
// read with `checkcast Number` (or the wrapper's accessor), and a discarded `!!` is popped after its check.
fun intCell() {
    var n: Int? = 1
    val g = { println(n!! + 3) }
    g()
}

fun longCell() {
    var n: Long? = 1L
    val g = { println(n!! + 3L) }
    g()
}

fun doubleCell() {
    var n: Double? = 1.5
    val g = { println(n!! + 3.0) }
    g()
}

fun boolCell() {
    var n: Boolean? = true
    val g = { println(n!!) }
    g()
}

fun charCell() {
    var n: Char? = 'a'
    val g = { println(n!!) }
    g()
}

fun valCapture() {
    val n: Int? = 2
    val g = { println(n!! + 3) }
    g()
}

fun statementCell() {
    var n: Int? = 4
    val g = { n!!; println(0) }
    g()
}

fun stringCell() {
    var n: Int? = 5
    val g = { println(n!!.toString()) }
    g()
}

fun paramCell(x: Int?) {
    var n: Int? = x
    val g = { println(n!! + 3) }
    g()
}

fun main() {
    intCell()
    longCell()
    doubleCell()
    boolCell()
    charCell()
    valCapture()
    statementCell()
    stringCell()
    paramCell(6)
}
