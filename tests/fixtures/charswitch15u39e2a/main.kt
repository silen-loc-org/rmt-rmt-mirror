// Row 15u39e2a: a `Char` local switched on by a subject-less `when` (two `c == ..` checks) keeps its `Char`
// descriptor, so the template part `$c` appends `append(C)`, not `append(I)`.
fun op(c: Char, i: Int): Int {
    var n = 0
    when {
        c == 'F' -> n = 1
        c == 'R' -> n = 2
        else -> throw IllegalStateException("unknown op '$c' at $i")
    }
    return n
}

fun op2(i: Int): Int {
    val c = 'X'
    when {
        c == 'F' -> return 1
        c == 'R' -> return 2
        else -> throw IllegalStateException("unknown op '$c' at $i")
    }
}

fun main() {
    println(op('F', 0))
    println(op('R', 1))
    try { println(op2(3)) } catch (e: IllegalStateException) { println(e.message) }
    try { println(op('X', 7)) } catch (e: IllegalStateException) { println(e.message) }
}
