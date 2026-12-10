// Row 15u39e2a: a `Char` local switched on by a subject-less `when` keeps its `Char` descriptor, so `$c` appends `C`.
fun op(c: Char, i: Int): Int {
    var n = 0
    when {
        c == 'F' -> n = 1
        c == 'R' -> n = 2
        else -> error("unknown op '$c' at $i")
    }
    return n
}

fun main() {
    println(op('F', 0))
    println(op('R', 1))
    try { println(op('X', 7)) } catch (e: IllegalStateException) { println(e.message) }
}
