// A Unit inline function without a lambda, called as a statement: the expansion ends with a `nop` on its closing line.
inline fun cond(x: Int) {
    println(x)
}

inline fun check(x: Int) {
    if (x > 0) println(x)
}

class Box(val v: Int) {
    fun show(k: Int) {
        cond(v + k)
    }
}

fun last(h: Int) {
    println(h)
    cond(h)
}

fun mid(h: Int) {
    check(h)
    println(h + 1)
}

fun twice(h: Int) {
    cond(h)
    cond(h + 1)
}

fun main() {
    last(1)
    mid(2)
    twice(3)
    Box(4).show(5)
    check(-1)
}
