// Branches of an `if` with `else` and of a `when` whose last statement is a discarded primitive value (`add`, `c + 1`).
fun fill(out: MutableList<Long>, c: Int): Int {
    if (c > 0) {
        var v = 0L
        v = v * 10 + c
        out.add(v)
    } else {
        out.clear()
    }
    return c
}

fun tick(out: MutableList<Long>, c: Int): Int {
    if (c > 0) {
        var v = 0L
        v = v + c
        c + 1
    } else {
        out.clear()
    }
    return c
}

fun pick(out: MutableList<Long>, c: Int) {
    when {
        c > 0 -> {
            var v = 0L
            v = v * 10 + c
            out.add(v)
        }
        else -> out.clear()
    }
}

fun main() {
    val out = mutableListOf<Long>()
    println(fill(out, 3))
    println(out)
    println(tick(out, 2))
    pick(out, 4)
    println(out)
}
