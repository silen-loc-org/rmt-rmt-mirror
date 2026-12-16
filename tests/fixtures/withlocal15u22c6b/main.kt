// A primitive local or parameter as the argument of `with` (row 15u22c6b): the line of the inlined
// parameter's store. Each shape is its own function, so no two inlined blocks share a method.
fun stmtLocal() {
    val xi = 5
    with(xi) { println(this) }
}

fun valLocal(): Int {
    val xi = 5
    val r = with(xi) { this + 1 }
    return r
}

fun paramStmt(p: Int) {
    with(p) { println(this) }
}

fun paramVal(p: Int): Int {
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

fun paramArith(p: Int) {
    with(p) { println(this + 2) }
}

fun main() {
    stmtLocal()
    println(valLocal())
    paramStmt(7)
    println(paramVal(4))
    charParam('z')
    println(charLocal())
    paramArith(3)
}
