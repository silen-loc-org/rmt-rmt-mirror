// A statement `when` whose branch is the `Unit` object (`else -> Unit`) writes a `nop` where the branch is,
// and the jumps to the end go past it. An `if` statement's `Unit` branch writes nothing.
var n = 0

fun t(o: Any?) {
    when (o) {
        is String -> n++
        else -> Unit
    }
}

fun u(o: Any?) {
    when (o) {
        is String -> n++
        is Int -> n--
        else -> Unit
    }
}

fun v(o: Any?) {
    when (o) {
        is String -> n++
        else -> {}
    }
}

fun w(o: Any?) {
    when (o) {
        is String -> Unit
        else -> n += 2
    }
}

fun main() {
    t("a")
    u(1)
    v(2)
    w("b")
    println(n)
}
