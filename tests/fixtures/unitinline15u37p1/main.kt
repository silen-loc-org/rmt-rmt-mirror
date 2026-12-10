inline fun cond(x: Int) {
    println(x)
}

inline fun check(x: Int) {
    if (x > 0) println(x)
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
}
